// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The history cutover (synthesis D37, D39): the one-way import of stored
//! traces, recall over access history, and the node facet. Temp stores only.

use std::collections::{BTreeMap, HashSet};

use muniment::Backend as _;
use pandect::access::AccessTransition;

use super::access_import_run::{IMPORT_MARKER, run};
use super::*;

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir()
        .join("turnstone-access-history-tests")
        .join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn event(from: Option<&str>, to: &str, transition: TraceTransition, at_ms: u64) -> TraceEvent {
    let page = |url: &str| PageRef {
        url: url.into(),
        title: None,
    };
    TraceEvent {
        from: from.map(page),
        to: page(to),
        transition,
        at_ms,
        dwell_ms: None,
        candidates: Vec::new(),
    }
}

/// Three stored segments over two personas, every event at its own time,
/// near now so recency scores are live.
fn fixture_traces() -> Vec<BrowsingTrace> {
    const DAY_MS: u64 = 24 * 60 * 60 * 1_000;
    // One reading of the clock, so every call builds the same corpus.
    static NOW: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let now = *NOW.get_or_init(now_ms);
    let at = |days_ago: u64, nth: u64| now - days_ago * DAY_MS - nth * 1_000;
    vec![
        BrowsingTrace::from_events(
            "persona-a",
            vec![
                event(None, "https://gazette.test/", TraceTransition::UrlTyped, at(9, 3)),
                event(
                    Some("https://gazette.test/"),
                    "https://gazette.test/sport",
                    TraceTransition::Unknown,
                    at(9, 2),
                ),
                event(
                    Some("https://gazette.test/sport"),
                    "https://gazette.test/",
                    TraceTransition::Back,
                    at(9, 1),
                ),
            ],
        ),
        BrowsingTrace::from_events(
            "persona-a",
            vec![
                event(None, "https://gazette.test/", TraceTransition::UrlTyped, at(2, 2)),
                event(
                    Some("https://gazette.test/"),
                    "https://harbour.test/tides",
                    TraceTransition::Unknown,
                    at(2, 1),
                ),
            ],
        ),
        BrowsingTrace::from_events(
            "persona-b",
            vec![
                event(None, "https://orchard.test/pears", TraceTransition::UrlTyped, at(1, 2)),
                event(
                    Some("https://orchard.test/pears"),
                    "https://gazette.test/",
                    TraceTransition::LinkClick,
                    at(1, 1),
                ),
            ],
        ),
    ]
}

fn save_fixture(store: &mut FjallStore) {
    pollster::block_on(eidetic::bootstrap(store)).unwrap();
    pollster::block_on(bootstrap_browsing_schema(store)).unwrap();
    for trace in fixture_traces() {
        pollster::block_on(eidetic::browsing::save_trace(store, &trace, now_ms())).unwrap();
    }
}

/// Every key the store holds with its bytes.
fn snapshot(store: &FjallStore) -> BTreeMap<String, Vec<u8>> {
    pollster::block_on(async {
        let mut all = BTreeMap::new();
        for key in store.list("").await.unwrap() {
            let bytes = store.get(&key).await.unwrap().unwrap();
            all.insert(key, bytes);
        }
        all
    })
}

fn event_count() -> usize {
    fixture_traces().iter().map(|trace| trace.events.len()).sum()
}

fn open(dir: &Path) -> (FjallStore, AccessLog) {
    let mut store = FjallStore::open(dir).unwrap();
    let log = AccessLog::load(&mut store).unwrap();
    (store, log)
}

#[test]
fn import_adds_each_record_once_and_a_second_run_adds_nothing() {
    let dir = temp_dir();
    let mut store = FjallStore::open(&dir).unwrap();
    save_fixture(&mut store);
    let before = snapshot(&store);
    let mut log = AccessLog::load(&mut store).unwrap();
    assert!(log.records().is_empty());

    let first = run(&mut store, &mut log, "device", None).unwrap();
    assert_eq!(first.added, event_count());
    assert!(first.complete && !first.skipped);

    let second = run(&mut store, &mut log, "device", None).unwrap();
    assert_eq!((second.added, second.skipped), (0, true), "the marker saves the walk");

    // Without the marker the derived ids are the guard.
    pollster::block_on(store.delete(IMPORT_MARKER)).unwrap();
    let third = run(&mut store, &mut log, "device", None).unwrap();
    assert_eq!((third.added, third.present), (0, event_count()));
    assert_eq!(log.records().len(), event_count());

    // A fresh read of the store agrees: no duplicate.
    drop((log, store));
    let (store, reread) = open(&dir);
    let ids: HashSet<_> = reread.records().iter().map(|r| r.record_id).collect();
    assert_eq!(reread.records().len(), event_count());
    assert_eq!(ids.len(), event_count());

    // Every manifest and blob the traces left is as it was, byte for byte.
    let after = snapshot(&store);
    for (key, bytes) in &before {
        assert_eq!(after.get(key), Some(bytes), "{key} changed");
    }
}

#[test]
fn an_interrupted_import_resumes_without_duplicates() {
    let dir = temp_dir();
    let mut store = FjallStore::open(&dir).unwrap();
    save_fixture(&mut store);
    let before = snapshot(&store);
    let mut log = AccessLog::load(&mut store).unwrap();

    let interrupted = run(&mut store, &mut log, "device", Some(3)).unwrap();
    assert_eq!(interrupted.added, 3);
    assert!(!interrupted.complete, "no marker after an interrupted run");
    assert!(!snapshot(&store).contains_key(IMPORT_MARKER));
    drop(log);
    drop(store);

    // The next open reads what the first pass saved and finishes the rest.
    let (mut store, mut log) = open(&dir);
    assert_eq!(log.records().len(), 3);
    let resumed = run(&mut store, &mut log, "device", None).unwrap();
    assert_eq!(resumed.added, event_count() - 3);
    assert_eq!(resumed.present, 3);
    assert!(resumed.complete);

    let ids: HashSet<_> = log.records().iter().map(|r| r.record_id).collect();
    assert_eq!(log.records().len(), event_count());
    assert_eq!(ids.len(), event_count(), "no record twice");

    let after = snapshot(&store);
    for (key, bytes) in &before {
        assert_eq!(after.get(key), Some(bytes), "{key} changed");
    }
}

#[test]
fn opening_a_session_imports_its_traces_and_reopening_adds_nothing() {
    let dir = temp_dir();
    {
        let mut store = FjallStore::open(&dir).unwrap();
        save_fixture(&mut store);
    }
    let library = crate::place::captured_collection::LocalCaptureLibrary::default();
    let limits = crate::research_storage::StorageLimits::default();
    let (store, log) = open_memory(&dir, &library, &limits).ok().unwrap();
    assert_eq!(log.records().len(), event_count());
    drop((store, log));
    let (_store, log) = open_memory(&dir, &library, &limits).ok().unwrap();
    assert_eq!(log.records().len(), event_count());
}

/// Recall over a trace corpus and recall over its imported access history
/// answer the same hits and the same frecency order.
#[test]
fn recall_over_traces_equals_recall_over_their_imported_history() {
    let texts = PageTexts::default();
    let original = fixture_traces();
    let from_traces =
        RecallIndex::mint(&temp_dir(), &original, &texts).expect("mint over traces");

    let dir = temp_dir();
    let mut store = FjallStore::open(&dir).unwrap();
    save_fixture(&mut store);
    let mut log = AccessLog::load(&mut store).unwrap();
    run(&mut store, &mut log, "device", None).unwrap();
    let imported = log.traces_with_titles(&HashMap::new());
    let from_history =
        RecallIndex::mint(&temp_dir(), &imported, &texts).expect("mint over history");

    for query in ["gazette", "harbour tides", "pears", "sport", "orchard gazette", "zzz"] {
        let hits = |index: &RecallIndex| -> Vec<(String, Option<String>, u64)> {
            index
                .search(query, 10, RecallConfig::default())
                .unwrap()
                .into_iter()
                .map(|hit| (hit.url, hit.title, hit.at_ms))
                .collect()
        };
        let (a, b) = (hits(&from_traces), hits(&from_history));
        assert_eq!(a, b, "hits for {query:?}");
        assert_eq!(
            from_traces.frecency_urls(query, 10),
            from_history.frecency_urls(query, 10),
            "frecency order for {query:?}"
        );
    }
    assert!(
        !from_history
            .search("gazette", 10, RecallConfig::default())
            .unwrap()
            .is_empty()
    );
}

/// What the actor saves is what a later open reads, and a synced-in record
/// the store lacks is copied in once.
#[test]
fn adopted_facet_records_are_saved_once() {
    let dir = temp_dir();
    let wake: Wake = std::sync::Arc::new(|| {});
    let (handle, rx) = spawn_trail(wake, dir.clone());
    let mut feed = TrailFeed::default();
    let visit = Visit {
        node: None,
        url: "https://synced.test/".into(),
        transition: TraceTransition::LinkClick,
        at_ms: now_ms(),
    };
    let record = feed.record("persona", "other-device", &visit);
    for _ in 0..2 {
        handle.command(TrailCommand::AdoptAccessRecords(vec![record.clone()]));
    }
    handle.command(TrailCommand::Recall {
        query: "synced".into(),
        limit: 5,
        sources: Vec::new(),
        config: RecallConfig::default(),
    });
    let Update::RecallHits { hits, .. } = rx.recv().unwrap() else {
        panic!("recall answers with hits");
    };
    assert_eq!(hits.len(), 1, "the adopted visit is recallable");
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(0);
    handle.command(TrailCommand::Release(ack_tx));
    ack_rx.recv().unwrap();
    let (_, log) = open(&dir);
    assert_eq!(log.records(), [record].as_slice());
}

/// A node's facet keeps the address that was visited, not the node's current
/// one (D39), and does not take a record twice.
#[test]
fn a_facet_visit_keeps_its_own_address() {
    let mut canvas = cartography::canvas::Canvas::new();
    canvas.visit("https://current.test/");
    let node = canvas
        .graph()
        .get_node_by_url("https://current.test/")
        .map(|(_, node)| node.id)
        .expect("the visited node");
    let mut feed = TrailFeed::default();
    let earlier = feed.record(
        "persona",
        "device",
        &Visit {
            node: Some(node),
            url: "https://earlier.test/".into(),
            transition: TraceTransition::UrlTyped,
            at_ms: 5,
        },
    );
    assert_eq!(earlier.container_id, node);
    assert!(access_facet::append_to_canvas(&mut canvas, node, &earlier).unwrap());
    assert!(!access_facet::append_to_canvas(&mut canvas, node, &earlier).unwrap());

    let (key, _) = canvas.graph().get_node_by_id(node).unwrap();
    let history = incipit_session::access::access_history(canvas.graph(), key).unwrap();
    assert_eq!(history.records, [earlier]);
    assert_eq!(history.records[0].transition, AccessTransition::UrlTyped);
}

fn release(handle: &ActorHandle<TrailCommand>) {
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(0);
    handle.command(TrailCommand::Release(ack_tx));
    ack_rx.recv().unwrap();
}

/// Opening a session copies the facet records its store lacks, once: the
/// graph's node facet holds two visits, the store one of them.
#[test]
fn session_open_copies_missing_facet_records_and_a_second_open_adds_nothing() {
    let mut app = crate::app::App::test_stub();
    let key = app.graph_runtimes.visit("https://synced.test/");
    let node = app.graph_runtimes.graph().get_node(key).unwrap().id;
    let mut feed = TrailFeed::default();
    let mut records = Vec::new();
    for (url, at_ms) in [("https://synced.test/a", 10), ("https://synced.test/b", 20)] {
        let visit = Visit {
            node: Some(node),
            url: url.into(),
            transition: TraceTransition::LinkClick,
            at_ms,
        };
        let record = feed.record("persona", "other-device", &visit);
        assert!(access_facet::append(&mut app, node, &record).unwrap());
        records.push(record);
    }
    assert_eq!(access_facet::facet_records(&app).len(), 2);

    let dir = temp_dir();
    let wake: Wake = std::sync::Arc::new(|| {});
    let (handle, rx) = spawn_trail(wake.clone(), dir.clone());
    handle.command(TrailCommand::Record {
        record: Box::new(records[0].clone()),
    });
    super::facet_backfill::open_and_copy(&mut feed, &mut app, &handle, &rx);
    release(&handle);
    let (store, log) = open(&dir);
    let mut ids: Vec<_> = log.records().iter().map(|r| r.record_id).collect();
    let mut want: Vec<_> = records.iter().map(|r| r.record_id).collect();
    ids.sort();
    want.sort();
    assert_eq!(ids, want, "the store holds exactly both records");
    drop(store);

    let (handle, rx) = spawn_trail(wake, dir.clone());
    super::facet_backfill::open_and_copy(&mut feed, &mut app, &handle, &rx);
    release(&handle);
    let (_store, log) = open(&dir);
    assert_eq!(log.records().len(), 2, "a second open adds nothing");
    let mut in_facets: Vec<_> = access_facet::facet_records(&app)
        .iter()
        .map(|r| r.record_id)
        .collect();
    in_facets.sort();
    assert_eq!(in_facets, want, "each visit is in the facet once, copied back or not");
}

/// Opening a session copies the other way too (D67): a store record whose
/// node's facet lacks it is appended there with its own address; a record
/// with no node is not; a second open adds nothing in either direction.
#[test]
fn session_open_copies_store_records_into_their_nodes_facets() {
    let mut app = crate::app::App::test_stub();
    let key = app.graph_runtimes.visit("https://current.test/");
    let node = app.graph_runtimes.graph().get_node(key).unwrap().id;
    let mut feed = TrailFeed::default();
    let visit = |node, url: &str, at_ms| Visit {
        node,
        url: url.into(),
        transition: TraceTransition::LinkClick,
        at_ms,
    };
    let held = feed.record("persona", "dev", &visit(Some(node), "https://earlier.test/", 10));
    let nodeless = feed.record("persona", "dev", &visit(None, "https://nowhere.test/", 20));
    let gone = feed.record(
        "persona",
        "dev",
        &visit(Some(uuid::Uuid::new_v4()), "https://gone.test/", 30),
    );
    let only_in_facet = feed.record("persona", "dev", &visit(Some(node), "https://facet.test/", 40));
    assert!(access_facet::append(&mut app, node, &only_in_facet).unwrap());

    let dir = temp_dir();
    let wake: Wake = std::sync::Arc::new(|| {});
    let (handle, rx) = spawn_trail(wake.clone(), dir.clone());
    for record in [&held, &nodeless, &gone] {
        handle.command(TrailCommand::Record {
            record: Box::new(record.clone()),
        });
    }
    super::facet_backfill::open_and_copy(&mut feed, &mut app, &handle, &rx);
    release(&handle);

    let in_facet = access_facet::facet_records(&app);
    let mut ids: Vec<_> = in_facet.iter().map(|r| r.record_id).collect();
    let mut want = vec![held.record_id, only_in_facet.record_id];
    ids.sort();
    want.sort();
    assert_eq!(ids, want, "the held visit is in the facet; the nodeless and gone ones are not");
    let copied = in_facet.iter().find(|r| r.record_id == held.record_id).unwrap();
    assert_eq!(copied, &held, "copied whole, with the address it was made at");
    assert_eq!(copied.address, "https://earlier.test/");
    let (store, log) = open(&dir);
    assert_eq!(log.records().len(), 4, "the facet-only visit reached the store");
    drop(store);

    let (handle, rx) = spawn_trail(wake, dir.clone());
    super::facet_backfill::open_and_copy(&mut feed, &mut app, &handle, &rx);
    release(&handle);
    assert_eq!(access_facet::facet_records(&app).len(), 2, "a second open adds nothing to the facets");
    let (_store, log) = open(&dir);
    assert_eq!(log.records().len(), 4, "or to the store");
}

/// A visit after a session switch names no page of the old session.
#[test]
fn a_cleared_chain_gives_the_next_visit_no_referrer() {
    let mut feed = TrailFeed::default();
    let visit = |url: &str| Visit {
        node: None,
        url: url.into(),
        transition: TraceTransition::LinkClick,
        at_ms: 1,
    };
    let first = feed.record("persona", "device", &visit("https://old.test/"));
    assert!(first.referring_address.is_none());
    let chained = feed.record("persona", "device", &visit("https://old.test/next"));
    assert_eq!(chained.referring_address.as_deref(), Some("https://old.test/"));
    feed.clear_chain();
    let fresh = feed.record("persona", "device", &visit("https://new.test/"));
    assert!(fresh.referring_address.is_none());
    assert!(fresh.referring_container_id.is_none());
}
