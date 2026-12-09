// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::saved_sources::{Content, Key, Selector, Target, address};

const ANNOTATION: &str = "blake3:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn content() -> Content {
    Content {
        edition: None,
        title: "Harbor notes".into(),
        origin: "https://www.harbor.test/notes?page=2".into(),
        captured_at_ms: 1_000,
        text: "retained words".into(),
        text_hash: eidetic::Hash::of(b"retained words").to_string(),
        raw_manifest: eidetic::Hash::of(b"raw response").to_string(),
    }
}

fn target(annotation: String, content: &Content) -> Target {
    Target {
        key: Key {
            session: crate::panes::SessionId::new(),
            graph: crate::panes::GraphId::new(),
            node: uuid::Uuid::new_v4(),
            annotation_manifest: annotation,
        },
        text_hash: content.text_hash.clone(),
        selector: Some(Selector { start: 0, end: 8 }),
    }
}

#[test]
fn a_closed_chip_reads_as_title_host_time_and_badge_with_no_digest() {
    let content = content();
    let target = target(format!("sealed-v1:{ANNOTATION}"), &content);
    let chip = ProvenanceChip::saved(
        "Harbor notes",
        &target,
        None,
        Some(&content),
        &jiff::tz::TimeZone::UTC,
    );
    assert_eq!(
        chip.collapsed_text(),
        "Harbor notes · harbor.test · 1 Jan 1970, 00:00 · Sealed"
    );
    let closed = chip.collapsed_text();
    for (_, value) in &chip.evidence {
        assert!(
            !closed.contains(value.as_str()),
            "the closed chip shows evidence value {value}"
        );
    }
    let node = target.key.node.to_string();
    for raw in ["blake3", "mere://", "sealed-v1", node.as_str()] {
        assert!(!closed.contains(raw), "the closed chip shows {raw}");
    }
}

#[test]
fn the_disclosure_holds_the_exact_address_times_and_digests() {
    let content = content();
    let target = target(format!("sealed-v1:{ANNOTATION}"), &content);
    let chip = ProvenanceChip::saved(
        "Harbor notes",
        &target,
        None,
        Some(&content),
        &jiff::tz::TimeZone::UTC,
    );
    let value = |key: &str| {
        chip.evidence
            .iter()
            .find(|(label, _)| label == key)
            .map(|(_, value)| value.as_str())
    };
    let stored = address(&target).unwrap();
    assert_eq!(value("Saved address"), Some(stored.as_str()));
    assert_eq!(value("Saved from"), Some(content.origin.as_str()));
    assert_eq!(value("Captured (UTC)"), Some("1970-01-01T00:00:01Z"));
    assert_eq!(
        value("Saved version"),
        Some(target.key.annotation_manifest.as_str())
    );
    assert_eq!(value("Text version"), Some(content.text_hash.as_str()));
    assert_eq!(value("Raw capture"), Some(content.raw_manifest.as_str()));
    assert_eq!(
        value("Source node"),
        Some(target.key.node.to_string().as_str())
    );
}

#[test]
fn copy_citation_is_the_stored_address_byte_for_byte() {
    let content = content();
    for annotation in [ANNOTATION.to_string(), format!("sealed-v1:{ANNOTATION}")] {
        let target = target(annotation, &content);
        let chip = ProvenanceChip::saved(
            "Harbor notes",
            &target,
            None,
            None,
            &jiff::tz::TimeZone::UTC,
        );
        assert_eq!(chip.citation, Some(address(&target).unwrap()));
    }
}

#[test]
fn the_badge_says_sealed_or_legacy_capture_and_nothing_else() {
    let content = content();
    let sealed = target(format!("sealed-v1:{ANNOTATION}"), &content);
    let legacy = target(ANNOTATION.to_string(), &content);
    let zone = jiff::tz::TimeZone::UTC;
    let chip = |target: &Target| ProvenanceChip::saved("Harbor notes", target, None, None, &zone);
    assert_eq!(chip(&sealed).badge, Some(Badge::Sealed));
    assert_eq!(chip(&legacy).badge, Some(Badge::LegacyCapture));
    assert_eq!(Badge::Sealed.label(), "Sealed");
    assert_eq!(Badge::LegacyCapture.label(), "Legacy capture");
}

#[test]
fn a_chip_without_retained_content_leaves_out_what_it_does_not_know() {
    let content = content();
    let target = target(ANNOTATION.to_string(), &content);
    let zone = jiff::tz::TimeZone::UTC;
    let known = ProvenanceChip::saved(
        "Harbor notes",
        &target,
        Some("gemini://capsule.test/log"),
        None,
        &zone,
    );
    assert_eq!(
        known.collapsed_text(),
        "Harbor notes · capsule.test · Legacy capture"
    );
    let bare = ProvenanceChip::saved("", &target, Some("not an address"), None, &zone);
    assert_eq!(bare.collapsed_text(), "Legacy capture");
}

#[test]
fn the_time_is_the_readers_local_time() {
    let east = jiff::tz::TimeZone::fixed(jiff::tz::offset(2));
    assert_eq!(local_time(1_000, &east), "1 Jan 1970, 02:00");
    assert_eq!(
        local_time(1_000, &jiff::tz::TimeZone::UTC),
        "1 Jan 1970, 00:00"
    );
}

#[test]
fn ids_digests_and_saved_addresses_are_evidence_and_readable_values_are_not() {
    for raw in [
        "9f1c2a34-5b6d-4e7f-8a9b-0c1d2e3f4a5b",
        "blake3:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "sealed-v1:blake3:aaaa",
        "ni:///sha-256;f4OxZX_x_FO5LcGBSKHWXfwtSx-j1ncoSt3SABJtkGk",
        "mere://saved-source/sealed-v1/a/b/c/d/e",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        assert!(is_raw_evidence(raw), "{raw} is evidence");
    }
    for readable in [
        "https://example.test/a",
        "mere://pane-migration",
        "Field Notes",
        "none",
        "3",
        "long-source-identity-long-source-identity-",
    ] {
        assert!(!is_raw_evidence(readable), "{readable} is readable");
    }
}

#[test]
fn section_evidence_is_labelled_by_section_and_skips_what_the_chip_holds() {
    let rows = vec![
        ("Title".to_string(), "Field Notes".to_string()),
        (
            "Node id".to_string(),
            "9f1c2a34-5b6d-4e7f-8a9b-0c1d2e3f4a5b".to_string(),
        ),
        (
            "URL".to_string(),
            "mere://saved-source/sealed-v1/a/b/c/d/e".to_string(),
        ),
    ];
    let held = vec![(
        "Saved address".to_string(),
        "mere://saved-source/sealed-v1/a/b/c/d/e".to_string(),
    )];
    assert_eq!(
        section_evidence("Node", &rows, &held),
        vec![(
            "Node · Node id".to_string(),
            "9f1c2a34-5b6d-4e7f-8a9b-0c1d2e3f4a5b".to_string()
        )]
    );
}
