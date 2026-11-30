// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use knot::KnotClipEvidenceStore;

pub(crate) fn fixture() -> (String, crate::saved_sources::Target) {
    fixture_with("café · 🐦 · café", 11, 15, "café")
}

fn fixture_with(text: &str, start: usize, end: usize, body: &str) -> (String, Target) {
    let target = crate::saved_sources::Target {
        key: crate::saved_sources::Key {
            session: crate::panes::SessionId::new(),
            graph: crate::panes::GraphId::new(),
            node: uuid::Uuid::new_v4(),
            annotation_manifest: eidetic::Hash::of(b"A1").to_string(),
        },
        text_hash: eidetic::Hash::of(text.as_bytes()).to_string(),
        selector: Some(crate::saved_sources::Selector { start, end }),
    };
    let content = crate::saved_sources::Content {
        edition: None,
        title: "A1".into(),
        origin: "https://gone.test/A".into(),
        captured_at_ms: 42,
        text: text.into(),
        text_hash: target.text_hash.clone(),
        raw_manifest: eidetic::Hash::of(b"raw").to_string(),
    };
    let clip = crate::saved_sources::clip(&content, &target).unwrap();
    assert!(clip.links.is_empty());
    let temp = tempfile::tempdir().unwrap();
    let mut store = knot::FileClipEvidenceStore::new(temp.path(), 4096);
    let reference = store
        .retain(&chirograph::KnotClipArtifactV1 {
            role: KnotClipArtifactRoleV1::ObservedRepresentation,
            media_type: clip.artifacts[0].media_type.clone(),
            canonical_uri: clip.artifacts[0].canonical_uri.clone(),
            bytes: clip.artifacts[0].bytes.clone(),
        })
        .unwrap();
    let value = serde_json::json!({"schema":chirograph::KNOT_CLIP_INSERT_SCHEMA_V2,"source_url":clip.source_url,"title":clip.title,"selectors":[KnotClipSelectorV1::TextPosition {artifact_role:KnotClipArtifactRoleV1::ObservedRepresentation,start:start as u64,end:end as u64},KnotClipSelectorV1::TextQuote {artifact_role:KnotClipArtifactRoleV1::ObservedRepresentation,exact:clip.text,prefix:None,suffix:None}],"evidence":[reference]});
    (
        format!(
            "# My authored observation\n\n```knot.clip.provenance\n{value}\n```\n\n# A1\n\n{body}\n"
        ),
        target,
    )
}

#[test]
fn saved_citation_binds_artifact_and_exact_range() {
    let (source, target) = fixture();
    let expected = crate::saved_sources::address(&target).unwrap();
    let reading = inventory(&source).unwrap();
    assert_eq!(reading.occurrences.len(), 1);
    assert_eq!(reading.occurrences[0].address, expected);
    assert_eq!(reading.occurrences[0].title, "A1");
    assert_eq!(
        knot::clip_citations(source.as_bytes()).unwrap()[0]
            .read_passage(0, "café · 🐦 · café".as_bytes())
            .unwrap(),
        "café"
    );
    for tampered in [
        source.replace("start=11", "start=10"),
        source.replace("\"start\":11", "\"start\":10"),
        source.replace(&expected, &expected.replace("start=11", "start=10")),
    ] {
        assert!(inventory(&tampered).is_err());
    }
    assert!(
        inventory(&source.replace("```knot.clip.provenance\n", "```knot.clip.provenance\n{"))
            .is_err()
    );
}

#[test]
fn inventory_keeps_occurrences_and_counts_exact_passages_once() {
    let (source, target) = fixture();
    let address = crate::saved_sources::address(&target).unwrap();
    let external = source.replace(&address, "https://external.test/passage");
    let earlier = source
        .replace("start=11&end=15", "start=0&end=4")
        .replace("\"start\":11", "\"start\":0")
        .replace("\"end\":15", "\"end\":4");
    let other_capture = source.replace(
        &eidetic::Hash::of(b"A1").to_hex(),
        &eidetic::Hash::of(b"B1").to_hex(),
    );
    let note = format!("{source}\n{external}\n{source}\n{earlier}\n{other_capture}");
    let reading = inventory(&note).unwrap();
    let occurrences = reading.occurrences_for(&target).collect::<Vec<_>>();
    assert_eq!(occurrences.len(), 2);
    assert_eq!((occurrences[0].ordinal, occurrences[1].ordinal), (1, 3));
    assert_ne!(occurrences[0].id, occurrences[1].id);
    assert_eq!(reading.groups.len(), 2);
    assert_eq!(reading.groups[0].key, target.key);
    assert_eq!(reading.groups[0].passages.len(), 2);
    assert_eq!(reading.groups[0].passages[0].target, target);
    assert_eq!(reading.groups[0].passages[0].address, address);
    assert_eq!(reading.groups[0].passages[0].title, "A1");
    assert_ne!(reading.groups[1].key, target.key);
    assert_eq!(reading.groups[1].passages.len(), 1);
    assert_eq!(reading.groups[0].passages[0].occurrence_indexes, [0, 1]);
    assert_eq!(
        reading.groups[0].passages[0].excerpt.as_deref(),
        Some("café")
    );

    let edited = inventory(&format!("{note}\nAn edit to the note.\n")).unwrap();
    assert_ne!(reading.occurrences[0].id, edited.occurrences[0].id);
}

#[test]
fn editor_locations_follow_each_clip_and_never_search_other_prose() {
    let (clip, _) = fixture();
    let note = format!("🐦 café in commentary\n\n{clip}\n{clip}");
    let reading = inventory(&note).unwrap();
    let [first, second] = reading.occurrences.as_slice() else {
        panic!("expected two authored occurrences")
    };
    let first_range = first.note_range.clone().unwrap();
    let second_range = second.note_range.clone().unwrap();
    assert_eq!(
        (&note[first_range.clone()], &note[second_range.clone()]),
        ("café", "café")
    );
    assert!(first_range.start > "🐦 café in commentary\n\n".len());
    assert!(first_range.end < second_range.start);

    for edited in [
        clip.replace("\n\ncafé\n", "\n\nA revised quotation.\n\ncafé\n"),
        clip.replace("\n# A1\n\ncafé\n", "\ncafé\n"),
        clip.replace("\n\ncafé\n", "\n\ncafé with an edited continuation.\n"),
        clip.replace("\n\ncafé\n", "\n"),
    ] {
        let edited = inventory(&format!("{edited}\n{clip}")).unwrap();
        assert!(edited.occurrences[0].note_range.is_none());
        assert_eq!(edited.occurrences[0].excerpt.as_deref(), Some("café"));
        assert!(edited.occurrences[1].note_range.is_some());
        assert_eq!(
            edited.groups[0].passages[0].excerpt.as_deref(),
            Some("café")
        );
    }
}

#[test]
fn editor_range_uses_the_rendered_multiline_bytes() {
    let exact = "🐦 *first*\n  deuxième   ";
    let raw_paragraph = "🐦 *first*\ndeuxième";
    let (note, _) = fixture_with(exact, 0, exact.chars().count(), raw_paragraph);
    let reading = inventory(&note).unwrap();
    let occurrence = &reading.occurrences[0];
    assert_eq!(occurrence.excerpt.as_deref(), Some(exact));
    assert_eq!(&note[occurrence.note_range.clone().unwrap()], raw_paragraph);
}

#[test]
fn conflicting_recorded_excerpts_do_not_label_a_shared_passage() {
    let (note, _) = fixture();
    let edited = note.replace("\"exact\":\"café\"", "\"exact\":\"fake\"");
    let reading = inventory(&format!("{note}\n{edited}")).unwrap();
    assert!(reading.groups[0].passages[0].excerpt.is_none());
    assert!(reading.occurrences[1].note_range.is_none());
}

#[test]
fn position_only_citation_can_open_without_claiming_visible_words() {
    let (note, target) = fixture();
    let open = note.find(FENCE_OPEN).unwrap() + FENCE_OPEN.len();
    let end = open + note[open..].find(FENCE_CLOSE).unwrap();
    let mut metadata: serde_json::Value = serde_json::from_str(&note[open..end]).unwrap();
    metadata["selectors"].as_array_mut().unwrap().truncate(1);
    let note = format!("{}{metadata}{}", &note[..open], &note[end..]);
    let reading = inventory(&note).unwrap();
    let occurrence = &reading.occurrences[0];
    assert_eq!(occurrence.target, target);
    assert!(occurrence.note_range.is_none());
    assert!(occurrence.excerpt.is_none());
}

#[test]
fn conflicting_selectors_disable_the_recorded_excerpt_and_jump() {
    let (note, target) = fixture();
    let open = note.find(FENCE_OPEN).unwrap() + FENCE_OPEN.len();
    let end = open + note[open..].find(FENCE_CLOSE).unwrap();
    let mut metadata: serde_json::Value = serde_json::from_str(&note[open..end]).unwrap();
    let selectors = metadata["selectors"].as_array_mut().unwrap();
    let mut conflict = selectors[1].clone();
    conflict["exact"] = "fake".into();
    selectors.push(conflict);
    let note = format!("{}{metadata}{}", &note[..open], &note[end..]);
    let reading = inventory(&note).unwrap();
    let occurrence = &reading.occurrences[0];
    assert_eq!(occurrence.target, target);
    assert!(occurrence.excerpt.is_none());
    assert!(occurrence.note_range.is_none());
}
