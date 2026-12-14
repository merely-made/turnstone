// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Held visits are filed where they happened (synthesis D51). Temp stores only.

use muniment::FjallStore;

use super::*;
use crate::panes::SessionId;

struct World {
    app: crate::app::App,
    a: SessionId,
    b: SessionId,
}

fn world() -> World {
    let root = std::env::temp_dir()
        .join("turnstone-held-visit-tests")
        .join(uuid::Uuid::new_v4().to_string());
    let mut app = crate::app::App::test_stub_at(root.clone());
    let (a, b) = (SessionId::new(), SessionId::new());
    for id in [a, b] {
        std::fs::create_dir_all(crate::session::session_dir(&root, id)).unwrap();
    }
    app.session_id = a;
    World { app, a, b }
}

fn dir_of(world: &World, id: SessionId) -> PathBuf {
    memory_dir(&crate::session::session_dir(&world.app.data_root, id))
}

fn visit(node: Option<uuid::Uuid>, url: &str) -> Visit {
    Visit {
        node,
        url: url.into(),
        transition: TraceTransition::LinkClick,
        at_ms: 1,
    }
}

/// The records a session's store holds, read once no actor holds it.
fn stored(world: &World, id: SessionId) -> Vec<pandect::access::AccessRecord> {
    let dir = dir_of(world, id);
    if !dir.exists() {
        return Vec::new();
    }
    let mut store = FjallStore::open(&dir).unwrap();
    let mut records = AccessLog::load(&mut store).unwrap().records().to_vec();
    records.sort_by_key(|record| record.at_ms);
    records
}

/// Switch the world to `id` the way the shell does: reopen the actor on its
/// store and start a fresh chain.
fn switch(
    world: &mut World,
    feed: &mut TrailFeed,
    handle: &ActorHandle<TrailCommand>,
    id: SessionId,
) {
    world.app.session_id = id;
    handle.command(TrailCommand::Reopen {
        directory: dir_of(world, id),
        capture_generation: uuid::Uuid::new_v4(),
    });
    feed.open_session(&world.app, handle);
}

fn release(handle: &ActorHandle<TrailCommand>) {
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(0);
    handle.command(TrailCommand::Release(ack_tx));
    ack_rx.recv().unwrap();
}

fn spawn(world: &World, id: SessionId) -> ActorHandle<TrailCommand> {
    let wake: Wake = std::sync::Arc::new(|| {});
    spawn_trail(wake, dir_of(world, id)).0
}

fn at(url: &str, at_ms: u64, node: Option<uuid::Uuid>) -> Visit {
    Visit {
        at_ms,
        ..visit(node, url)
    }
}

/// A node of the open (B) graph, which no held visit of A may touch.
fn node_of_open_graph(world: &mut World) -> uuid::Uuid {
    let key = world.app.graph_runtimes.visit("https://open.test/");
    world.app.graph_runtimes.graph().get_node(key).unwrap().id
}

#[test]
fn visits_held_in_a_are_filed_in_a_after_a_switch_to_b() {
    let mut world = world();
    let node = node_of_open_graph(&mut world);
    let handle = spawn(&world, world.a);
    let mut feed = TrailFeed::default();
    let cap = 10;
    assert!(feed.hold(world.a, at("https://a.test/1", 1, Some(node)), cap));
    assert!(feed.hold(world.a, at("https://a.test/2", 2, Some(node)), cap));
    let b = world.b;
    switch(&mut world, &mut feed, &handle, b);
    feed.file_pending(&mut world.app, &handle, "persona");
    release(&handle);

    let in_a = stored(&world, world.a);
    assert_eq!(in_a.len(), 2, "A's store gains both");
    assert!(in_a[0].referring_address.is_none());
    assert_eq!(in_a[1].referring_address.as_deref(), Some("https://a.test/1"));
    assert!(stored(&world, world.b).is_empty(), "B's store gains nothing");
    assert!(
        access_facet::facet_records(&world.app).is_empty(),
        "B's graph gains nothing"
    );

    // A second unlock has nothing left to file.
    let handle = spawn(&world, world.b);
    feed.file_pending(&mut world.app, &handle, "persona");
    release(&handle);
    assert_eq!(stored(&world, world.a).len(), 2);
    assert!(stored(&world, world.b).is_empty());
}

/// A visit held while locked and filed into a session that was not open is in
/// its node's facet once that session opens (D67), and a second open adds
/// nothing.
#[test]
fn a_held_visit_filed_into_a_closed_session_reaches_its_nodes_facet_at_open() {
    let mut world = world();
    let node = node_of_open_graph(&mut world);
    let (a, b) = (world.a, world.b);
    world.app.session_id = b;
    let handle = spawn(&world, b);
    let mut feed = TrailFeed::default();
    assert!(feed.hold(a, at("https://a.test/held", 1, Some(node)), 10));
    feed.file_pending(&mut world.app, &handle, "persona");
    release(&handle);
    assert_eq!(stored(&world, a).len(), 1, "A's store has it");
    assert!(access_facet::facet_records(&world.app).is_empty(), "the facet does not yet");

    world.app.session_id = a;
    let wake: Wake = std::sync::Arc::new(|| {});
    let (handle, rx) = spawn_trail(wake, dir_of(&world, a));
    super::facet_backfill::open_and_copy(&mut feed, &mut world.app, &handle, &rx);
    release(&handle);
    let in_facet = access_facet::facet_records(&world.app);
    assert_eq!(in_facet.len(), 1, "A opening copies it to the node");
    assert_eq!(in_facet[0].container_id, node);
    assert_eq!(in_facet[0].address, "https://a.test/held");

    let wake: Wake = std::sync::Arc::new(|| {});
    let (handle, rx) = spawn_trail(wake, dir_of(&world, a));
    super::facet_backfill::open_and_copy(&mut feed, &mut world.app, &handle, &rx);
    release(&handle);
    assert_eq!(access_facet::facet_records(&world.app).len(), 1, "a second open adds nothing");
    assert_eq!(stored(&world, a).len(), 1);
}

#[test]
fn visits_held_in_a_and_b_land_in_their_own_stores() {
    let mut world = world();
    let node = node_of_open_graph(&mut world);
    let handle = spawn(&world, world.a);
    let mut feed = TrailFeed::default();
    let (a, b) = (world.a, world.b);
    feed.hold(a, at("https://a.test/1", 1, None), 10);
    switch(&mut world, &mut feed, &handle, b);
    feed.hold(b, at("https://b.test/1", 2, Some(node)), 10);
    feed.hold(a, at("https://a.test/2", 3, None), 10);
    feed.hold(b, at("https://b.test/2", 4, Some(node)), 10);
    feed.file_pending(&mut world.app, &handle, "persona");
    release(&handle);

    let in_a = stored(&world, a);
    let in_b = stored(&world, b);
    let urls = |records: &[pandect::access::AccessRecord]| {
        records.iter().map(|r| r.address.clone()).collect::<Vec<_>>()
    };
    assert_eq!(urls(&in_a), ["https://a.test/1", "https://a.test/2"]);
    assert_eq!(urls(&in_b), ["https://b.test/1", "https://b.test/2"]);
    assert!(in_b[0].referring_address.is_none(), "no referrer from A");
    assert_eq!(in_b[1].referring_address.as_deref(), Some("https://b.test/1"));
    assert_eq!(in_a[1].referring_address.as_deref(), Some("https://a.test/1"));
    assert_eq!(
        access_facet::facet_records(&world.app).len(),
        2,
        "only the open session's visits reach its graph"
    );
}

#[test]
fn a_purged_sessions_visits_are_dropped_and_the_rest_filed() {
    let mut world = world();
    let handle = spawn(&world, world.a);
    let mut feed = TrailFeed::default();
    let gone = SessionId::new();
    let b = world.b;
    feed.hold(gone, at("https://gone.test/", 1, None), 10);
    feed.hold(b, at("https://b.test/", 2, None), 10);
    feed.hold(world.a, at("https://a.test/", 3, None), 10);
    feed.file_pending(&mut world.app, &handle, "persona");
    release(&handle);

    assert_eq!(stored(&world, world.a).len(), 1);
    assert_eq!(stored(&world, b).len(), 1);
    assert!(!dir_of(&world, gone).exists(), "nothing is made for it");
}

#[test]
fn a_trashed_session_that_can_be_recovered_still_gets_its_visits() {
    let mut world = world();
    let handle = spawn(&world, world.a);
    let mut feed = TrailFeed::default();
    let b = world.b;
    feed.hold(b, at("https://b.test/", 1, None), 10);
    let root = world.app.data_root.clone();
    let trash = crate::session::sessions_root(&root).join(crate::session::manifest_store::TRASH_DIR);
    std::fs::create_dir_all(&trash).unwrap();
    std::fs::rename(
        crate::session::session_dir(&root, b),
        trash.join(b.as_uuid().to_string()),
    )
    .unwrap();
    feed.file_pending(&mut world.app, &handle, "persona");
    release(&handle);

    let dir = memory_dir(&trash.join(b.as_uuid().to_string()));
    let mut store = FjallStore::open(&dir).unwrap();
    let log = AccessLog::load(&mut store).unwrap();
    assert_eq!(log.records().len(), 1);
}

#[test]
fn filing_the_same_records_twice_saves_them_once() {
    let world = world();
    let handle = spawn(&world, world.a);
    let mut feed = TrailFeed::default();
    let record = feed.record("persona", "device", &visit(None, "https://b.test/"));
    let directory = dir_of(&world, world.b);
    for _ in 0..2 {
        handle.command(TrailCommand::FileAccessRecords {
            directory: directory.clone(),
            records: vec![record.clone()],
        });
    }
    release(&handle);
    assert_eq!(stored(&world, world.b), [record]);
}

#[test]
fn the_cap_is_one_cap_across_sessions() {
    let world = world();
    let mut feed = TrailFeed::default();
    assert!(feed.hold(world.a, visit(None, "https://a.test/"), 2));
    assert!(feed.hold(world.b, visit(None, "https://b.test/"), 2));
    assert!(!feed.hold(world.a, visit(None, "https://a.test/2"), 2));
}
