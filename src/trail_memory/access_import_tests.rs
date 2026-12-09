// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn page(url: &str) -> PageRef {
    PageRef {
        url: url.into(),
        title: None,
    }
}

fn event(from: Option<&str>, to: &str, transition: TraceTransition, at_ms: u64) -> TraceEvent {
    TraceEvent {
        from: from.map(page),
        to: page(to),
        transition,
        at_ms,
        dwell_ms: None,
        candidates: Vec::new(),
    }
}

fn context() -> ImportContext<'static> {
    ImportContext {
        device: "device-a",
        application: "turnstone",
        handler: "turnstone",
        privacy: PrivacyClass::TrustedPeersOnly,
    }
}

fn container(url: &str) -> Uuid {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&blake3::hash(url.as_bytes()).as_bytes()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

fn segments() -> Vec<BrowsingTrace> {
    vec![
        BrowsingTrace::from_events(
            "owner-a",
            vec![
                event(None, "https://a.example/", TraceTransition::UrlTyped, 10),
                event(
                    Some("https://a.example/"),
                    "https://b.example/",
                    TraceTransition::Unknown,
                    20,
                ),
                // Two events in one millisecond keep their stored order.
                event(
                    Some("https://b.example/"),
                    "https://a.example/",
                    TraceTransition::Back,
                    20,
                ),
            ],
        ),
        BrowsingTrace::from_events(
            "owner-a",
            vec![event(
                Some("https://a.example/"),
                "https://a.example/",
                TraceTransition::Reload,
                30,
            )],
        ),
        BrowsingTrace::from_events(
            "owner-b",
            vec![event(
                None,
                "gemini://capsule.example/",
                TraceTransition::Forward,
                15,
            )],
        ),
    ]
}

fn imported(segments: &[BrowsingTrace]) -> Vec<AccessRecord> {
    segments
        .iter()
        .flat_map(|trace| imported_records(trace, &context(), &container))
        .collect()
}

fn events_by_owner(traces: &[BrowsingTrace]) -> BTreeMap<String, Vec<TraceEvent>> {
    let mut by_owner: BTreeMap<String, Vec<TraceEvent>> = BTreeMap::new();
    for trace in traces {
        by_owner
            .entry(trace.owner.clone())
            .or_default()
            .extend(trace.events.iter().cloned());
    }
    by_owner
}

#[test]
fn imported_history_reads_back_as_the_same_events_per_owner() {
    let segments = segments();
    let mut records = imported(&segments);
    // Access history has no stored order of its own.
    records.reverse();
    assert_eq!(
        events_by_owner(&traces_from_records(&records)),
        events_by_owner(&segments)
    );
}

#[test]
fn converting_a_segment_twice_yields_the_same_records() {
    let segments = segments();
    assert_eq!(imported(&segments), imported(&segments));
    let ids: std::collections::BTreeSet<Uuid> = imported(&segments)
        .iter()
        .map(|record| record.record_id)
        .collect();
    assert_eq!(ids.len(), 5, "every stored event has its own record id");
}

#[test]
fn an_imported_record_names_its_origin_and_its_referrer() {
    let records = imported(&segments());
    let second = &records[1];
    assert_eq!(second.capture_source, IMPORT_CAPTURE_SOURCE);
    assert_eq!(second.persona, "owner-a");
    assert_eq!(second.address, "https://b.example/");
    assert_eq!(second.container_id, container("https://b.example/"));
    assert_eq!(
        second.referring_address.as_deref(),
        Some("https://a.example/")
    );
    assert_eq!(
        second.referring_container_id,
        Some(container("https://a.example/"))
    );
    assert_eq!(second.action, AccessAction::Open);
    assert_eq!(second.privacy, PrivacyClass::TrustedPeersOnly);
    assert_eq!(records[0].referring_address, None);
}

#[test]
fn only_opens_read_back_as_traversals() {
    let mut records = imported(&segments());
    records[0].action = AccessAction::Examine;
    let traces = traces_from_records(&records);
    let owner_a = traces
        .iter()
        .find(|trace| trace.owner == "owner-a")
        .expect("owner-a has opens");
    assert_eq!(owner_a.events.len(), 3);
}

#[test]
fn every_transition_survives_the_round_trip() {
    for transition in [
        TraceTransition::LinkClick,
        TraceTransition::UrlTyped,
        TraceTransition::Back,
        TraceTransition::Forward,
        TraceTransition::Reload,
        TraceTransition::Redirect,
        TraceTransition::TabSpawn,
        TraceTransition::Restore,
        TraceTransition::Imported,
        TraceTransition::Unknown,
    ] {
        assert_eq!(trace_transition(access_transition(transition)), transition);
    }
}
