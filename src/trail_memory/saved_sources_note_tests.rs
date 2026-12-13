// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::fs;

use chirograph::{
    EditableTextV1, InsertKnotClipV2, IntentInvocation, IntentResult, KNOT_CLIP_INSERT_INTENT,
    KnotClipArtifactRoleV1, KnotClipArtifactV1, KnotClipSelectorV1, PresentationCodec,
    ResourceRequest,
};
use graphshell_endpoint::{IntentSink, PresentationSource, ProjectionCatalog, ProjectionSource};
use knot::{FileClipEvidenceStore, KnotEndpoint, KnotWriteGrant};

use super::super::{Admission, Content, FjallStore, Target, resolve_with_budget};
use crate::knot_saved_citations::inventory_with_context;
use crate::panes::{GraphId, SessionId};
use crate::research_storage::StorageLimits;
use crate::saved_sources::{Key, Selector, clip, parse_address, validate_selector};
use crate::source_capture::{CaptureRequest, SourceIdentity};
use crate::trail_memory::sealed_capture;

const QUOTE: &str = "The bird 🐦 returns at dawn.";
const OTHER: &str = "The second observation was logged.";

fn keep_source(
    store: &mut FjallStore,
    sealer: &dyn eidetic::PayloadSealer,
    session: SessionId,
    graph: GraphId,
    title: &str,
    body: &str,
) -> (Admission, Content) {
    let url = format!("https://offline.invalid/{title}");
    let html = format!("<html><main><h1>{title}</h1><p>{body}</p></main></html>");
    let document = crate::content::FetchedDocument {
        bytes: html.as_bytes().to_vec(),
        body: html,
        content_type: Some("text/html; charset=utf-8".into()),
        effective_url: Some(url.clone()),
        http_response: None,
        acquired_at_ms: 1,
    };
    let request = CaptureRequest {
        id: uuid::Uuid::new_v4(),
        session,
        graph,
        node: uuid::Uuid::new_v4(),
        url: url.clone(),
        source: Some(SourceIdentity::of(&document)),
        keep: true,
    };
    let stored = sealed_capture::capture_request(store, sealer, &request, Some(&document)).unwrap();
    sealed_capture::acknowledge(store, sealer, &request).unwrap();
    let admission = Admission {
        key: Key {
            session,
            graph,
            node: request.node,
            annotation_manifest: stored.annotation_manifest,
        },
        occurrence: 0,
        title: title.into(),
        url,
        error: None,
    };
    let content = sealed_capture::content(store, sealer, &admission).unwrap();
    (admission, content)
}

fn retain_passage(
    endpoint: &mut KnotEndpoint,
    admission: &Admission,
    content: &Content,
    exact: &str,
) -> String {
    let byte_start = content.text.find(exact).unwrap();
    let start = content.text[..byte_start].chars().count();
    let end = start + exact.chars().count();
    let target = Target {
        key: admission.key.clone(),
        text_hash: content.text_hash.clone(),
        selector: Some(Selector { start, end }),
    };
    let mut clip = clip(content, &target).unwrap();
    let artifact = clip.artifacts.pop().unwrap();
    let role = KnotClipArtifactRoleV1::ObservedRepresentation;
    let request = endpoint.describe().projections.remove(0).request;
    let snapshot = endpoint.snapshot(request).unwrap();
    let (instance, offer) = snapshot
        .scene
        .active_items_in_order()
        .into_iter()
        .find_map(|(instance, _)| {
            snapshot
                .presentation
                .offers_for(instance)?
                .iter()
                .find(|offer| offer.codec == PresentationCodec::EditableTextV1)
                .map(|offer| (instance, offer))
        })
        .expect("the note advertises its editable resource");
    let response = endpoint
        .resource(ResourceRequest {
            session: snapshot.session.clone(),
            resource: offer.resource,
        })
        .unwrap();
    let editable: EditableTextV1 = serde_json::from_slice(&response.bytes).unwrap();
    let payload = InsertKnotClipV2 {
        base_token: editable.base_token,
        source_url: clip.source_url,
        title: clip.title,
        selectors: vec![
            KnotClipSelectorV1::TextPosition {
                artifact_role: role,
                start: start as u64,
                end: end as u64,
            },
            KnotClipSelectorV1::TextQuote {
                artifact_role: role,
                exact: clip.text.clone(),
                prefix: None,
                suffix: None,
            },
        ],
        knot_body: format!("{}\n", clip.text),
        artifacts: vec![KnotClipArtifactV1 {
            role,
            media_type: artifact.media_type,
            canonical_uri: artifact.canonical_uri,
            bytes: artifact.bytes,
        }],
        fidelity: vec![],
        discovered_edges: vec![],
    };
    let result = endpoint
        .invoke(IntentInvocation {
            session: snapshot.session,
            target: instance,
            observed_epoch: snapshot.scene.epoch,
            observed_revision: snapshot.scene.revision,
            intent: KNOT_CLIP_INSERT_INTENT.into(),
            payload: chirograph::wire::encode(&payload).unwrap(),
        })
        .unwrap();
    assert_eq!(result, IntentResult::Accepted);
    editable.address
}

#[test]
fn saved_note_citations_and_distinct_passage_shares_reopen_offline() {
    let root = tempfile::tempdir().unwrap();
    let sealed_path = root.path().join("captured");
    let legacy_path = root.path().join("legacy");
    let notes_path = root.path().join("notes");
    let evidence_path = root.path().join("evidence");
    fs::create_dir(&notes_path).unwrap();
    let note_path = notes_path.join("field.djot");
    fs::write(&note_path, "# Field observations\n").unwrap();
    let sealer = sporran::WalletEpochSealer::from_epoch(
        pandect::PersonaId(uuid::Uuid::from_u128(27)),
        sporran::KeyEpochId(uuid::Uuid::from_u128(29)),
        b"offline saved note citation fixture",
    );
    let session = SessionId::new();
    let graph = GraphId::new();
    let (a, b, note_address) = {
        let mut sealed = FjallStore::open(&sealed_path).unwrap();
        let (a, content_a) = keep_source(
            &mut sealed,
            &sealer,
            session,
            graph,
            "Field-note",
            &format!("An unrelated observer wrote: {QUOTE}"),
        );
        let (b, content_b) = keep_source(
            &mut sealed,
            &sealer,
            session,
            graph,
            "Ledger",
            &format!("Élodie recorded this first: {QUOTE} {OTHER}"),
        );
        let mut endpoint =
            KnotEndpoint::open_writable(&notes_path, KnotWriteGrant::new(65536)).unwrap();
        endpoint.grant_clip_evidence(FileClipEvidenceStore::new(&evidence_path, 8192));
        retain_passage(&mut endpoint, &b, &content_b, QUOTE);
        retain_passage(&mut endpoint, &b, &content_b, QUOTE);
        retain_passage(&mut endpoint, &a, &content_a, QUOTE);
        let note_address = retain_passage(&mut endpoint, &b, &content_b, OTHER);
        (a, b, note_address)
    };

    let limits = StorageLimits::default();
    let legacy = FjallStore::open_with_limits(&legacy_path, limits.owner()).unwrap();
    let sealed = FjallStore::open_with_limits(&sealed_path, limits.owner()).unwrap();
    let note = fs::read_to_string(&note_path).unwrap();
    assert!(knot::clip_citations(note.as_bytes()).unwrap().is_empty());
    let records = knot::KnotClipCitationIndex::new(&evidence_path)
        .citations(&note_address, &note)
        .unwrap();
    let reading = inventory_with_context(&note, blake3::hash(note.as_bytes()), records.clone()).unwrap();
    assert_eq!(reading.occurrences.len(), 4);
    assert_ne!(reading.occurrences[0].id, reading.occurrences[1].id);
    assert_eq!(reading.groups.len(), 2);
    let expected = [(&b, QUOTE, 2), (&b, OTHER, 1), (&a, QUOTE, 1)];
    let passages = reading.groups.iter().flat_map(|group| &group.passages);
    assert_eq!(passages.clone().count(), expected.len());
    // Ambiguous duplicates have no current position. Their groups are
    // identified by target rather than an invented document ordering.
    for (admission, exact, count) in expected {
        let passage = passages.clone().find(|p| {
            p.target.key == admission.key && p.excerpt.as_deref() == Some(exact)
        }).unwrap();
        let member_target = parse_address(&passage.address).unwrap().unwrap();
        assert_eq!(member_target, passage.target);
        assert_eq!(member_target.key, admission.key);
        let open = |target: &Target| {
            resolve_with_budget(
                &legacy,
                Some(&sealed),
                Some(&sealer),
                admission,
                target,
                limits.budget(),
            )
            .unwrap()
        };
        let member = open(&member_target);
        assert_eq!(member.origin, admission.url);
        assert_eq!(
            validate_selector(&member, &member_target)
                .unwrap()
                .as_deref(),
            Some(exact)
        );
        let wires = reading.occurrences_for(&member_target).collect::<Vec<_>>();
        assert_eq!(wires.len(), count);
        for wire in wires {
            let wire_target = parse_address(&wire.address).unwrap().unwrap();
            assert_eq!(wire_target, member_target);
            let source = open(&wire_target);
            assert_eq!(source.origin, member.origin);
            assert_eq!(source.text, member.text);
            let citation = &records[wire.ordinal - 1].citation;
            let artifact = &citation.evidence[0];
            let bytes = fs::read(evidence_path.join("blake3").join(&artifact.digest)).unwrap();
            assert_eq!(bytes.as_slice(), source.text.as_bytes());
            assert_eq!(citation.read_passage(0, &bytes).unwrap(), exact);
            assert_eq!(
                validate_selector(&source, &wire_target).unwrap().as_deref(),
                Some(exact)
            );
        }
    }
}
