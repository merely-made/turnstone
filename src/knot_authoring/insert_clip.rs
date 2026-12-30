use super::*;

struct ExpectedAppend {
    address: String,
    base: Vec<u8>,
    revision: String,
    evidence: bool,
}

impl ExpectedAppend {
    fn matches(&self, note: &EditableTextV1) -> bool {
        self.address == note.address
            && self.base != note.base_token
            && blake3::hash(note.source.as_bytes()).to_hex().as_str() == self.revision
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn insert_clip(
    retained: &mut RetainedEndpointSession,
    mounted: &mut Option<ProjectionSession>,
    bindings: &mut BTreeMap<String, DocumentBinding>,
    subscribers: &BTreeMap<u64, Subscriber>,
    address: &str,
    expected_base: Option<Vec<u8>>,
    clip: PendingClip,
    status: &Arc<Mutex<KnotClipStatus>>,
    wake: &Wake,
    visiting: bool,
) -> KnotClipStatus {
    let signed = clip.signing.clone().map(|signing| {
        let created_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let edition = signing.sign(
            &clip.source_url,
            clip.title.as_deref(),
            clip.selector.as_deref(),
            &clip.knot_body,
            created_ms,
        );
        (signing, edition)
    });
    let mut sent = None;
    let result = ensure_binding(retained, mounted, bindings, address).and_then(|binding| {
        if expected_base
            .as_ref()
            .is_some_and(|base| base != &binding.editable.base_token)
        {
            return Err(
                "The Knot destination revision changed; choose or retry the current note.".into(),
            );
        }
        let evidence = binding.clip_action.payload_schema == KNOT_CLIP_INSERT_SCHEMA_V2;
        if !clip.artifacts.is_empty() && !evidence {
            return Err("This Knot destination cannot retain citation evidence.".into());
        }
        if evidence && clip.artifacts.is_empty() {
            return Err(
                "this clip lane supplied no source artifact for Knot evidence retention".into(),
            );
        }
        let session = mounted
            .as_ref()
            .expect("ensure_binding mounted the session");
        sent = Some(ExpectedAppend {
            address: binding.editable.address,
            base: binding.editable.base_token.clone(),
            revision: knot::KnotClipAppend::new(binding.editable.source, &clip.knot_body)
                .revision(),
            evidence,
        });
        if evidence {
            retained.invoke(
                session,
                binding.target,
                &binding.clip_action,
                &InsertKnotClipV2 {
                    base_token: binding.editable.base_token.clone(),
                    source_url: clip.source_url,
                    title: clip.title,
                    selectors: clip.selectors,
                    knot_body: clip.knot_body,
                    artifacts: clip.artifacts,
                    fidelity: clip.fidelity,
                    discovered_edges: clip.discovered_edges,
                },
            )
        } else {
            retained.invoke(
                session,
                binding.target,
                &binding.clip_action,
                &InsertKnotClipV1 {
                    base_token: binding.editable.base_token.clone(),
                    source_url: clip.source_url,
                    title: clip.title,
                    selector: clip.selector,
                    knot_body: clip.knot_body,
                },
            )
        }
    });
    let citation_error = sent.as_ref().is_some_and(|append| append.evidence)
        && result
            .as_ref()
            .is_err_and(|error| knot::KnotClipAppend::citation_needs_reconciliation(error));
    let next = match result {
        Ok(IntentResult::Stale { .. }) => KnotClipStatus::Stale,
        Ok(IntentResult::Rejected { reason }) => KnotClipStatus::Rejected(reason),
        Err(error) if sent.is_none() => KnotClipStatus::Rejected(error),
        Err(_) if !citation_error => KnotClipStatus::Unconfirmed,
        Ok(IntentResult::Accepted) | Err(_) => {
            // Any subscriber can wake the retained session and a failed
            // call need not send a notice. Read back this target instead
            // of waiting for a bell or repeating the write.
            let session = mounted.as_ref().expect("session remains mounted");
            let confirmed = retained.resnapshot(session).and_then(|()| {
                // InstanceId is a position in one projection. An atomic
                // file replacement can reorder *every* note. Resolve the
                // same disclosed address on this endpoint after the save.
                bindings.clear();
                resolve_binding(retained, session, address)
            });
            match (confirmed, sent) {
                (Ok(current), Some(append)) if append.matches(&current.editable) => {
                    bindings.insert(address.to_string(), current);
                    if citation_error {
                        KnotClipStatus::SavedWithoutCitation {
                            revision: append.revision,
                        }
                    } else {
                        KnotClipStatus::Saved
                    }
                },
                _ => KnotClipStatus::Unconfirmed,
            }
        },
    };
    if let Some((signing, edition)) = signed
        && matches!(next, KnotClipStatus::Saved)
    {
        signing.record(edition);
    }
    if matches!(next, KnotClipStatus::Unconfirmed) {
        bindings.clear();
    }
    if let Ok(mut current) = status.lock() {
        *current = next.clone();
    }
    if matches!(
        next,
        KnotClipStatus::Saved | KnotClipStatus::SavedWithoutCitation { .. }
    ) && let Some(session) = mounted.as_ref()
    {
        refresh_subscribers(retained, session, bindings, subscribers, wake, visiting);
    }
    wake();
    next
}

#[cfg(test)]
#[test]
fn notebook_confirmation_requires_the_destination_new_base_and_entire_postimage() {
    let append = knot::KnotClipAppend::new("old".into(), "selection");
    let expected = ExpectedAppend {
        address: "file:///field.djot".into(),
        base: vec![1],
        revision: append.revision(),
        evidence: true,
    };
    let mut note = EditableTextV1 {
        address: "file:///field.djot".into(),
        media_type: "text/vnd.djot".into(),
        encoding: chirograph::TextEncoding::Utf8,
        source: append.source,
        base_token: vec![2],
        public_revision: None,
        derived: None,
    };
    assert!(expected.matches(&note));
    note.address = "file:///copy.djot".into();
    assert!(!expected.matches(&note));
    note.address.clone_from(&expected.address);
    note.base_token = vec![1];
    assert!(!expected.matches(&note));
    note.base_token = vec![3];
    note.source.push_str("someone else's edit");
    assert!(!expected.matches(&note));
}
