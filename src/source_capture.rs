use periplus::{AcceptAll, FacetError, FacetId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceIdentity {
    pub hash: String,
    pub body_hash: String,
    pub effective_url: Option<String>,
    pub content_type: Option<String>,
    pub acquired_at_ms: u64,
}

impl SourceIdentity {
    pub(crate) fn of(document: &crate::content::FetchedDocument) -> Self {
        Self {
            hash: eidetic::Hash::of(&document.bytes).to_string(),
            body_hash: eidetic::Hash::of(document.body.as_bytes()).to_string(),
            effective_url: document.effective_url.clone(),
            content_type: document.content_type.clone(),
            acquired_at_ms: document.acquired_at_ms,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCaptureTarget {
    pub session: crate::panes::SessionId,
    pub graph: crate::panes::GraphId,
    pub node: uuid::Uuid,
    pub url: String,
    pub source: SourceIdentity,
    pub capture_generation: uuid::Uuid,
    pub source_admission: uuid::Uuid,
}

impl SourceCaptureTarget {
    pub(crate) fn keep_label(&self) -> &'static str {
        if fetch::peer::is_address(&self.url) {
            "Keep this edition"
        } else {
            "Save source and keep"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRequest {
    pub id: uuid::Uuid,
    pub session: crate::panes::SessionId,
    pub graph: crate::panes::GraphId,
    pub node: uuid::Uuid,
    pub url: String,
    pub source: Option<SourceIdentity>,
    #[serde(default)]
    pub keep: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturePhase {
    Depositing,
    Deposited,
    PendingSave,
    Failed,
    Saved,
    Recoverable,
}

#[derive(Clone, Debug)]
pub struct CaptureAttempt {
    pub request: CaptureRequest,
    pub stored: Option<crate::action::StoredSourceDocument>,
    pub phase: CapturePhase,
    pub error: Option<String>,
    pub(crate) source_admission: Option<uuid::Uuid>,
    pub(crate) ordinal: u64,
    pub(crate) admitted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DepositReceipt {
    #[serde(default)]
    pub saved: bool,
    pub request: CaptureRequest,
    pub stored: Option<crate::action::StoredSourceDocument>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum CaptureAttachment {
    Legacy {
        request: CaptureRequest,
        stored: crate::action::StoredSourceDocument,
    },
    Sealed {
        version: SealedAttachmentVersion,
        request_id: uuid::Uuid,
        request_digest: String,
        stored: crate::action::StoredSourceDocument,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum SealedAttachmentVersion {
    #[serde(rename = "sealed-v1")]
    V1,
}

fn request_digest(request: &CaptureRequest) -> String {
    blake3::hash(&serde_json::to_vec(request).expect("capture request serializes"))
        .to_hex()
        .to_string()
}
impl CaptureAttachment {
    fn request_id(&self) -> uuid::Uuid {
        match self {
            Self::Legacy { request, .. } => request.id,
            Self::Sealed { request_id, .. } => *request_id,
        }
    }
    fn stored(&self) -> &crate::action::StoredSourceDocument {
        match self {
            Self::Legacy { stored, .. } | Self::Sealed { stored, .. } => stored,
        }
    }
    fn matches(&self, request: &CaptureRequest) -> bool {
        match self {
            Self::Legacy { request: held, .. } => held == request,
            Self::Sealed {
                request_id,
                request_digest: held,
                ..
            } => *request_id == request.id && *held == request_digest(request),
        }
    }
}

const ATTACHMENTS_FACET: &str = "capture.source-requests/v1";

pub(crate) fn discard_copied_request_admission(
    facets: &mut pandect::NodeFacetStore,
    node: uuid::Uuid,
) {
    facets.remove(&node, &FacetId::new(ATTACHMENTS_FACET));
}

fn attachment_records(
    facets: &pandect::NodeFacetStore,
    node: uuid::Uuid,
) -> Result<Vec<CaptureAttachment>, String> {
    let series: Vec<String> =
        match facets.get(&node, &FacetId::new(SOURCE_CAPTURE_REFERENCES_FACET)) {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|error| format!("capture reference series is unreadable: {error}"))?,
            None => Vec::new(),
        };
    let records: Vec<CaptureAttachment> = match facets.get(&node, &FacetId::new(ATTACHMENTS_FACET))
    {
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|error| format!("capture request ledger is unreadable: {error}"))?,
        None => Vec::new(),
    };
    let mut ids = std::collections::HashSet::new();
    let mut unclaimed: Vec<_> = series.iter().collect();
    for record in &records {
        if matches!(record, CaptureAttachment::Legacy { request, stored } if request.node != node || stored.annotation_manifest.starts_with("sealed-v1:"))
            || matches!(record, CaptureAttachment::Sealed { stored, .. } if !stored.annotation_manifest.starts_with("sealed-v1:"))
            || !ids.insert(record.request_id())
        {
            return Err("capture request ledger and references disagree".into());
        }
        let claimed = unclaimed
            .iter()
            .position(|reference| **reference == record.stored().annotation_manifest);
        if claimed.map(|at| unclaimed.swap_remove(at)).is_none() {
            return Err("capture request ledger and references disagree".into());
        }
    }
    Ok(records)
}

pub(crate) fn attached(
    facets: &pandect::NodeFacetStore,
    request: &CaptureRequest,
) -> Option<crate::action::StoredSourceDocument> {
    Some(
        attachment_records(facets, request.node)
            .ok()?
            .into_iter()
            .find(|entry| entry.matches(request))?
            .stored()
            .clone(),
    )
}

pub(crate) fn attach_reference(
    facets: &mut pandect::NodeFacetStore,
    node: uuid::Uuid,
    request: &CaptureRequest,
    stored: &crate::action::StoredSourceDocument,
) -> Result<(), String> {
    if node != request.node {
        return Err("capture member identity mismatch".into());
    }
    let key = FacetId::new(ATTACHMENTS_FACET);
    let mut receipts = attachment_records(facets, node)?;
    if let Some(existing) = receipts
        .iter()
        .find(|entry| entry.request_id() == request.id)
    {
        return if existing.matches(request) && existing.stored() == stored {
            Ok(())
        } else {
            Err("capture request identity was reused for different evidence".into())
        };
    }
    let mut replacement = facets.clone();
    append_reference(&mut replacement, node, stored.annotation_manifest.clone())
        .map_err(|error| error.to_string())?;
    receipts.push(if stored.annotation_manifest.starts_with("sealed-v1:") {
        CaptureAttachment::Sealed {
            version: SealedAttachmentVersion::V1,
            request_id: request.id,
            request_digest: request_digest(request),
            stored: stored.clone(),
        }
    } else {
        CaptureAttachment::Legacy {
            request: request.clone(),
            stored: stored.clone(),
        }
    });
    replacement
        .set(node, key, serde_json::json!(receipts), &AcceptAll)
        .map_err(|error| error.to_string())?;
    *facets = replacement;
    Ok(())
}

pub(crate) fn attach_arrival(
    facets: &mut pandect::NodeFacetStore,
    request: &CaptureRequest,
    stored: &crate::action::StoredSourceDocument,
) -> Result<(), String> {
    let node = request.node;
    let mut held = attachment_records(facets, node)?;
    if held.iter().any(|entry| entry.request_id() == request.id) {
        return Err("this source is attached already".into());
    }
    held.push(CaptureAttachment::Sealed {
        version: SealedAttachmentVersion::V1,
        request_id: request.id,
        request_digest: request_digest(request),
        stored: stored.clone(),
    });
    let mut attached = facets.clone();
    let key = FacetId::new(ATTACHMENTS_FACET);
    attached
        .set(node, key, serde_json::json!(held), &AcceptAll)
        .map_err(|error| error.to_string())?;
    attachment_records(&attached, node)?;
    *facets = attached;
    Ok(())
}

pub const SOURCE_CAPTURE_REFERENCES_FACET: &str = browsing::SAVED_SOURCES;

pub fn references(facets: &pandect::NodeFacetStore, node: uuid::Uuid) -> Vec<String> {
    facets
        .get(&node, &FacetId::new(SOURCE_CAPTURE_REFERENCES_FACET))
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect()
}

pub fn append_reference(
    facets: &mut pandect::NodeFacetStore,
    node: uuid::Uuid,
    annotation_manifest: String,
) -> Result<(), FacetError> {
    let mut series = references(facets, node);
    series.push(annotation_manifest);
    facets.set(
        node,
        FacetId::new(SOURCE_CAPTURE_REFERENCES_FACET),
        serde_json::json!(series),
        &AcceptAll,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_attachment_keeps_only_request_identity_and_preserves_exact_replay() {
        let node = uuid::Uuid::new_v4();
        let request = CaptureRequest {
            id: uuid::Uuid::new_v4(),
            session: crate::panes::SessionId::new(),
            graph: crate::panes::GraphId::new(),
            node,
            url: "https://private.example/canary".into(),
            source: Some(SourceIdentity {
                hash: "hash".into(),
                body_hash: "body".into(),
                effective_url: Some("https://private.example/canary".into()),
                content_type: Some("text/html".into()),
                acquired_at_ms: 987654321,
            }),
            keep: true,
        };
        let stored = crate::action::StoredSourceDocument {
            raw_manifest: "blake3:raw".into(),
            annotation_manifest: "sealed-v1:blake3:annotation".into(),
        };
        let mut facets = pandect::NodeFacetStore::new();
        attach_reference(&mut facets, node, &request, &stored).unwrap();
        assert_eq!(attached(&facets, &request), Some(stored.clone()));
        let encoded = facets
            .get(&node, &FacetId::new(ATTACHMENTS_FACET))
            .unwrap()
            .to_string();
        assert!(!encoded.contains("private.example"));
        assert!(!encoded.contains("987654321"));
        assert!(!encoded.contains("text/html"));
        let mut changed = request.clone();
        changed.url = "https://other.invalid".into();
        assert_eq!(attached(&facets, &changed), None);
        assert!(attach_reference(&mut facets, node, &changed, &stored).is_err());
    }

    #[test]
    fn a_source_from_another_device_attaches_only_to_a_page_that_names_it() {
        let node = uuid::Uuid::new_v4();
        let mut facets = pandect::NodeFacetStore::new();
        let stored = |name: &str| crate::action::StoredSourceDocument {
            raw_manifest: "blake3:raw".into(),
            annotation_manifest: format!("sealed-v1:blake3:{name}"),
        };
        let request = || CaptureRequest {
            id: uuid::Uuid::new_v4(),
            session: crate::panes::SessionId::new(),
            graph: crate::panes::GraphId::new(),
            node,
            url: "https://example.test/".into(),
            source: None,
            keep: true,
        };
        let named = ["first", "second", "third"];
        for name in named {
            append_reference(&mut facets, node, stored(name).annotation_manifest).unwrap();
        }
        let requests = named.map(|name| (request(), stored(name)));
        for at in [1, 2, 0] {
            let (request, stored) = &requests[at];
            attach_arrival(&mut facets, request, stored).unwrap();
            assert_eq!(attached(&facets, request).as_ref(), Some(stored));
            assert!(attach_arrival(&mut facets, request, stored).is_err());
        }
        assert!(attach_arrival(&mut facets, &request(), &stored("unnamed")).is_err());
        assert_eq!(
            references(&facets, node).len(),
            3,
            "the shared list is untouched"
        );
    }

    #[test]
    fn references_survive_facet_round_trip_in_capture_order() {
        let root = std::env::temp_dir().join(format!(
            "turnstone-source-capture-facet-{}",
            uuid::Uuid::new_v4()
        ));
        let node = uuid::Uuid::new_v4();
        let mut facets = pandect::NodeFacetStore::new();
        append_reference(&mut facets, node, "annotation-a".into()).unwrap();
        append_reference(&mut facets, node, "annotation-b".into()).unwrap();
        crate::session::save_node_facets(&root, &facets);

        let reopened = crate::session::load_node_facets(&root).unwrap();
        assert_eq!(
            references(&reopened, node),
            vec!["annotation-a".to_string(), "annotation-b".to_string()],
            "the facet is a durable ordered reference series"
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
