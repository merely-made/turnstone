//! One selected, permission-bound representation for native and web storage.
//! The caller must establish a fresh retain grant before storing these bytes.
use chirograph::document::{Reading, Selector};
use eidetic::{
    ProvenanceRecord, Timestamp, TrustEnvelope,
    clip_profile::{ClipSourceV1, PortableClipV1},
};
use gather::portable_clip::{
    CaptureContext, InternalLink, LocalClip, PartInput, SelectionReading, requires_export_grant,
};
use graphshell_client::remote::parts::Selection;
use std::collections::BTreeMap;

impl super::Views {
    /// Forget private selections, previews and queued commands immediately.
    /// Carry only the pane identifier across the boundary, so a failed
    /// operation doesn't look like a successful save or a silent collapse.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn lose_custody(&mut self) {
        self.panes.retain(|_, view| {
            if view.visible.is_empty() {
                return false;
            }
            *view = Default::default();
            view.status =
                "Profile connection changed · parts closed · check pending attachments on return"
                    .into();
            true
        });
    }
    /// Respect the view's closed-document budget for private media too.
    pub fn retains_clip(&self, member: uuid::Uuid, reading: &Reading) -> bool {
        self.panes.values().any(|view| {
            view.maps
                .get(&member)
                .is_some_and(|map| *map.edition() == reading.edition)
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn retire_clip(&mut self, member: uuid::Uuid, reading: &Reading) {
        for view in self.panes.values_mut() {
            if !view
                .maps
                .get(&member)
                .is_some_and(|m| *m.edition() == reading.edition)
            {
                continue;
            }
            view.maps.remove(&member);
            view.visible.retain(|m| *m != member);
            view.closed.retain(|m| *m != member);
            view.ordered.retain(|t| t.edition != reading.edition);
            view.crossing.remove(&member);
            if view.active == Some(member) {
                view.active = view.visible.last().copied();
                view.current = None;
                view.input = None;
                view.status.clear();
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn custody_loss_clears_drafts_and_mentions_only_affected_panes() {
    let mut views = super::Views::default();
    let pane = super::PaneId(1);
    let hidden = super::PaneId(2);
    let visible = views.get(pane);
    visible.visible.push(uuid::Uuid::new_v4());
    visible.input = Some(("Share", "private".into()));
    visible.status = "private".into();
    visible
        .jobs
        .push(super::Job::Expand(uuid::Uuid::new_v4(), false));
    views.get(hidden).status = "private".into();
    views.lose_custody();
    assert!(views.drain().is_empty());
    assert!(!views.panes.contains_key(&hidden));
    let view = views.get(pane);
    assert!(view.input.is_none() && view.visible.is_empty());
    assert!(view.status.contains("parts closed"));
    assert!(!view.status.contains("private"));
}

pub fn is_timed(media: &str) -> bool {
    matches!(
        media,
        "audio/wav"
            | "audio/x-wav"
            | "audio/mpeg"
            | "audio/mp4"
            | "audio/ogg"
            | "audio/webm"
            | "video/mp4"
            | "video/webm"
    )
}

pub fn material(
    mut selection: Selection,
    now_ms: u64,
) -> Result<(PortableClipV1, Vec<PartInput>, CaptureContext), String> {
    selection.validate()?;
    let edition = selection.reading.edition.clone();
    let mut parts = Vec::new();
    let mut anchors = Vec::new();
    let mut first = BTreeMap::<String, String>::new();
    let mut assets = BTreeMap::<String, String>::new();
    for part in &mut selection.reading.parts {
        let mut append = |field: &str, bytes: Vec<u8>, mime: &str| {
            let name = format!("disclosed-{}", parts.len());
            parts.push(PartInput {
                name: name.clone(),
                role: field.into(),
                media_type: mime.to_owned(),
                bytes,
                dependencies: vec![],
            });
            name
        };
        if let Some(text) = &mut part.text {
            first.insert(
                part.id.clone(),
                append("text", std::mem::take(text).into_bytes(), "text/plain"),
            );
        }
        for asset in &part.assets {
            if let Some(previous) = assets.get(asset) {
                first
                    .entry(part.id.clone())
                    .or_insert_with(|| previous.clone());
                continue;
            }
            let data = selection
                .assets
                .remove(asset)
                .ok_or("Missing selected asset")?;
            let name = if is_timed(&part.kind) {
                let interval = part
                    .selectors
                    .iter()
                    .find_map(|s| match s {
                        Selector::Time {
                            track,
                            start: 0,
                            end,
                            rate,
                        } if track == asset && *end > 0 && *rate > 0 => Some((*end, *rate)),
                        _ => None,
                    })
                    .ok_or("Missing selected interval")?;
                let name = append("segment", data, &part.kind);
                anchors.push(gather::portable_clip::segment_anchor(
                    &name, interval.0, interval.1,
                ));
                name
            } else {
                let format =
                    image::guess_format(&data).map_err(|_| "Unsupported selection media")?;
                append("image", data, format.to_mime_type())
            };
            first.entry(part.id.clone()).or_insert_with(|| name.clone());
            assets.insert(asset.clone(), name);
        }
        if part.text.is_none() && part.assets.is_empty() {
            first.insert(
                part.id.clone(),
                append("heading", part.label.as_bytes().to_vec(), "text/plain"),
            );
        }
    }
    let reading = SelectionReading {
        version: 1,
        roots: selection
            .reading
            .roots
            .iter()
            .filter_map(|id| first.get(id).cloned())
            .collect(),
        links: selection
            .reading
            .edges
            .iter()
            .filter_map(|edge| {
                Some(InternalLink {
                    from: first.get(&edge.from)?.clone(),
                    to: first.get(&edge.to)?.clone(),
                })
            })
            .collect(),
    };
    let source = ClipSourceV1 {
        owner: Some(selection.credit),
        entity: edition.resource,
        revision: Some(edition.revision.clone()),
    };
    let context = CaptureContext {
        source: source.clone(),
        capture_id: edition.revision,
        provenance: ProvenanceRecord::self_imported("permitted retained guest selection"),
        trust: TrustEnvelope::self_asserted(),
        captured_at: Timestamp(now_ms),
    };
    let clip = PortableClipV1 {
        version: 1,
        clip_id: source.entity.clone(),
        capture_id: context.capture_id.clone(),
        title: "Retained contribution".into(),
        source,
        source_evidence: serde_json::json!({
            "custody":"invited-selection/v1", "selection":reading,
            "reading":selection.reading, "assets":assets,
        }),
        parts: vec![],
        anchors,
        tags: vec![],
    };
    Ok((clip, parts, context))
}

mod local;
pub use local::{RetainedReading, retained_reading};

pub fn reopen_deposit(local: &LocalClip) -> Result<Selection, String> {
    if !requires_export_grant(&local.clip) {
        return Err("Not an invited selection".into());
    }
    let credit = local.clip.source.owner.clone().ok_or("Missing credit")?;
    let evidence = &local.clip.source_evidence;
    let mut reading: Reading =
        serde_json::from_value(evidence["reading"].clone()).map_err(|e| e.to_string())?;
    let inventory: BTreeMap<String, String> =
        serde_json::from_value(evidence["assets"].clone()).map_err(|e| e.to_string())?;
    let bytes = |key: &str| -> Result<&Vec<u8>, String> {
        let part = local
            .clip
            .parts
            .iter()
            .find(|p| p.name == key)
            .ok_or("Missing retained member")?;
        local
            .payloads
            .iter()
            .find(|p| p.id == part.manifest)
            .map(|p| &p.bytes)
            .ok_or_else(|| "Missing retained body".into())
    };
    let mut text_fields = local.clip.parts.iter().filter(|p| p.role == "text");
    for part in &mut reading.parts {
        if let Some(text) = &mut part.text {
            let field = text_fields.next().ok_or("Incomplete text reading")?;
            *text = std::str::from_utf8(bytes(&field.name)?)
                .map_err(|_| "Invalid retained text")?
                .to_owned();
        }
    }
    if text_fields.next().is_some() {
        return Err("Unreferenced text in retained reading".into());
    }
    let mut assets = BTreeMap::new();
    for (asset, member) in inventory {
        assets.insert(asset, bytes(&member)?.clone());
    }
    let selection = Selection {
        reading,
        credit,
        assets,
    };
    selection.validate()?;
    Ok(selection)
}
