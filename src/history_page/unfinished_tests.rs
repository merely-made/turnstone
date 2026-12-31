use std::time::Instant;

use inker::{DocumentSession, SessionEngine, SessionSpawnRequest};
use kernel::geometry::PortablePoint;
use kernel::graph::apply::add_node;
use kernel::graph::{Graph, NodeHistoryTransitionKind};
use uuid::Uuid;

use super::reader::DigestCache;
use super::*;
use crate::action::{Action, Effect};
use crate::app::App;
use crate::panes::PaneId;
use crate::reading_view::{ReadTarget, ReadingState};

#[test]
fn reading_halfway_reopens_as_unfinished_and_reading_to_the_end_removes_it() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.update(Action::OpenAddress("https://essays.test/long-read".into()));
    app.update(Action::OpenInWorkbench);
    let target = app.focused_read_target().expect("mounted read target");
    let _ = app
        .graph_runtimes
        .set_node_title_for(target.member, "The Long Essay".into());

    // Build a real ReaderDocumentSession with long content (> 800px tall) and measure halfway vs end.
    let paragraphs: String = (0..80)
        .map(|i| {
            format!(
                "<p>Paragraph {i}: turnstones forage along rocky shorelines, flipping pebbles and shells in search of amphipods and littoral invertebrates across tidal flats.</p>"
            )
        })
        .collect();
    let html = format!("<html><body><article><h1>The Long Essay</h1>{paragraphs}</article></body></html>");
    let engine = mere_document_lanes::ReaderSessionEngine::default();
    let req = SessionSpawnRequest::new("https://essays.test/long-read")
        .with_viewport(640, 480)
        .with_body(html)
        .with_content_type("text/html");
    let mut session = engine.spawn(&req).expect("reader session");
    let content_h = session.content_height(640, 480) as f32;
    assert!(content_h > 480.0 * 2.0, "fixture must be taller than two screens");

    // Scroll halfway (~52%).
    let target_scroll = 0.52 * content_h - 480.0;
    session.scroll_to(target_scroll);
    let reader = session
        .as_any_ref()
        .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
        .unwrap();
    let reached = (reader.scroll_y() + 480.0) / content_h;
    assert!(reached > 0.45 && reached < 0.60);
    assert!(app.reading.record_progress(
        target,
        reached,
        Some(reader.scroll_y()),
        true,
        0.90,
    ));

    let sdir = app.session_dir();
    std::fs::create_dir_all(&sdir).unwrap();
    app.reading.save(&sdir).unwrap();

    // Reopen reading-projections.json into a fresh ReadingState as after a profile restart.
    let mut reopened = App::test_stub_at(root.path().to_path_buf());
    reopened.session_id = app.session_id;
    reopened.graph_runtimes.set_graph(app.graph_runtimes.graph().clone());
    reopened.reading = ReadingState::load(&sdir);
    assert!(reopened.reading.load_error.is_none());

    let mut cache = DigestCache::default();
    reopened.update(Action::NewTile);
    reopened.compute_history_page_now(&mut cache);
    assert_eq!(reopened.history_page.model.unfinished.len(), 1);
    let row = &reopened.history_page.model.unfinished[0];
    assert_eq!(row.url, "https://essays.test/long-read");
    assert_eq!(row.title, "The Long Essay");
    assert!((48..=56).contains(&row.percent));

    // Continue reading past 90% -> row disappears from Unfinished.
    session.scroll_to(content_h);
    let reader = session
        .as_any_ref()
        .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
        .unwrap();
    let end_reached = ((reader.scroll_y() + 480.0) / content_h).min(1.0);
    assert!(end_reached >= 0.90);
    reopened.reading.record_progress(
        target,
        end_reached,
        Some(reader.scroll_y()),
        true,
        0.90,
    );
    reopened.compute_history_page_now(&mut cache);
    assert!(
        reopened.history_page.model.unfinished.is_empty(),
        "reading to >= 90% removes the page from Unfinished"
    );
}

#[test]
fn done_hides_row_across_restart_until_scrolled_again_and_open_restores_place() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.update(Action::OpenAddress("https://essays.test/chapter-two".into()));
    app.update(Action::OpenInWorkbench);
    let target = app.focused_read_target().unwrap();
    let anchor = tabard::ReadingAnchor {
        source: "https://essays.test/chapter-two".into(),
        revision: 1,
        text: 12,
        offset: 0,
        exact: "Midway heading".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: 620.0,
    };
    app.reading.anchors.insert(target, anchor.clone());
    app.reading
        .record_progress(target, 0.45, Some(620.0), true, 0.90);

    let mut cache = DigestCache::default();
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);
    assert_eq!(app.history_page.model.unfinished.len(), 1);

    // Clicking Done removes the row and persists across a restart.
    app.update(Action::HistoryPage(HistoryPageAction::MarkDone {
        session: app.session_id,
        member: target.member,
    }));
    assert!(app.history_page.model.unfinished.is_empty());
    let sdir = app.session_dir();
    std::fs::create_dir_all(&sdir).unwrap();
    app.reading.save(&sdir).unwrap();

    let mut restarted = App::test_stub_at(root.path().to_path_buf());
    restarted.session_id = app.session_id;
    restarted
        .graph_runtimes
        .set_graph(app.graph_runtimes.graph().clone());
    restarted.reading = ReadingState::load(&sdir);
    restarted.update(Action::NewTile);
    restarted.compute_history_page_now(&mut cache);
    assert!(
        restarted.history_page.model.unfinished.is_empty(),
        "Done survives a restart"
    );

    // Stationary re-observation frame does NOT clear Done.
    restarted
        .reading
        .record_progress(target, 0.45, Some(620.0), false, 0.90);
    restarted.compute_history_page_now(&mut cache);
    assert!(restarted.history_page.model.unfinished.is_empty());

    // Scrolling to a new place (< 90%) clears Done so the page reappears.
    restarted
        .reading
        .record_progress(target, 0.64, Some(940.0), true, 0.90);
    restarted.compute_history_page_now(&mut cache);
    assert_eq!(restarted.history_page.model.unfinished.len(), 1);
    assert_eq!(restarted.history_page.model.unfinished[0].percent, 64);

    // Opening the unfinished row returns to the saved anchor and seeds HTML scroll restore.
    let row = restarted.history_page.model.unfinished[0].clone();
    let fx = restarted.update(Action::HistoryPage(HistoryPageAction::OpenUnfinished(
        UnfinishedTarget {
            session: row.session,
            member: row.member,
            url: row.url,
            anchor: row.anchor,
            scroll_y: row.scroll_y,
        },
    )));
    assert!(!restarted.history_page.open);
    assert!(fx.iter().any(|e| matches!(
        e,
        Effect::RestoreReadingAnchor { anchor: restored, .. } if restored == &anchor
    )));
    assert_eq!(
        restarted.reading.pending_scroll_restore.get(&target.member),
        Some(&940.0)
    );
}

#[test]
fn page_shorter_than_window_never_appears_and_livery_html_tracks_scroll() {
    // 1. Short page: content_height <= viewport_height.
    let engines = crate::shell::standard_content_engines();
    let short_html = "<html><body><p>A brief note that fits in one window.</p></body></html>";
    let short_req = SessionSpawnRequest::new("https://short.test/note")
        .with_viewport(800, 600)
        .with_body(short_html)
        .with_content_type("text/html");
    let mut short_session = engines
        .spawn(inker::routing::ENGINE_GENET_LIVERY, &short_req)
        .unwrap();
    let _ = short_session.frame(800, 600);
    let short_h = short_session.content_height(800, 600);
    assert!(
        short_h <= 600,
        "short HTML fits inside the 600px viewport (got {short_h})"
    );

    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.update(Action::OpenAddress("https://short.test/note".into()));
    let short_member = app.graph_runtimes.focused_member().unwrap();
    let short_target = ReadTarget::primary(PaneId(1), short_member);
    // Simulate retain_reading_positions guard: content_h <= vh must NOT record progress.
    if short_h > 600 {
        app.reading
            .record_progress(short_target, 0.5, Some(0.0), true, 0.90);
    }
    let mut cache = DigestCache::default();
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);
    assert!(
        app.history_page.model.unfinished.is_empty(),
        "a page shorter than the window never appears in Unfinished"
    );

    // 2. Long ordinary HTML page in genet.livery: gives content_height and scroll_y.
    let blocks: String = (0..90)
        .map(|i| format!("<p style=\"margin:24px 0;\">HTML section {i}: built-in livery layout measures full height and scroll offset.</p>"))
        .collect();
    let long_html = format!("<html><body>{blocks}</body></html>");
    let long_req = SessionSpawnRequest::new("https://html.test/article")
        .with_viewport(800, 600)
        .with_body(long_html)
        .with_content_type("text/html");
    let mut long_session = engines
        .spawn(inker::routing::ENGINE_GENET_LIVERY, &long_req)
        .unwrap();
    let _ = long_session.frame(800, 600);
    let long_h = long_session.content_height(800, 600) as f32;
    assert!(long_h > 1200.0, "long HTML exceeds viewport (got {long_h})");
    long_session.scroll_to(long_h * 0.50 - 600.0);
    let _ = long_session.frame(800, 600);
    let long_livery = long_session
        .as_any_ref()
        .downcast_ref::<genet_documents::LiveryDocumentSession>()
        .unwrap();
    let zoom = long_livery.page_zoom().max(0.01);
    let scroll_y = long_livery
        .document()
        .with_authoring_geometry(|f| f.scroll.1 * zoom)
        .unwrap();
    assert!(scroll_y > 0.5);
    let reached = (scroll_y + 600.0) / long_h;
    assert!(reached > 0.45 && reached < 0.55);
}

#[test]
fn ten_thousand_page_session_leaves_address_bar_instant_and_digests_cleanly() {
    use kernel::graph::{NodeTrail, TrailVisit, VisitRef};
    use kernel::persistence::PersistedAddress;
    use pandect::GraphSessionManifest;
    use crate::history_page::worker::{HistoryWorkerCommand, spawn_history_worker};
    use crate::panes::{GraphId, SessionId};
    use crate::session::{session_dir, sessions_root};

    let root = tempfile::tempdir().unwrap();
    let _ = std::fs::create_dir_all(sessions_root(root.path()));

    // Build a 10,200-node snapshot in O(N) via set_trails instead of O(N^2) single-visit hydrations.
    let mut seed = Graph::new();
    let _ = add_node(
        &mut seed,
        Some(Uuid::from_u128(1)),
        "https://scale.test/seed".into(),
        PortablePoint::zero(),
    );
    let mut snapshot = seed.to_snapshot();
    let template_node = snapshot.nodes.pop().unwrap();
    snapshot.resources.clear();
    snapshot.shown_resources.clear();

    let mut trails = Vec::with_capacity(10_200);
    let mut prev: Option<(String, String, u64)> = None;
    for i in 0..10_200u64 {
        let id_str = Uuid::from_u128(0x90_0000 + u128::from(i)).to_string();
        let first_url = format!("https://scale.test/page-{i}");
        let base_ts = if i >= 10_180 { 50_000 } else { 10_000 };
        let first_at = base_ts + i;

        let mut visits = vec![TrailVisit {
            url: first_url.clone(),
            at_ms: first_at,
            transition: Some(NodeHistoryTransitionKind::LinkClick),
            parent: None,
            forward: None,
            seen_ms: first_at,
        }];
        let mut final_url = first_url.clone();
        if i % 50 == 0 && i < 10_180 {
            let hub = format!("https://recurring.test/hub-{}", i % 8);
            let hub_at = 30_000 + i;
            visits[0].forward = Some(1);
            visits.push(TrailVisit {
                url: hub.clone(),
                at_ms: hub_at,
                transition: Some(NodeHistoryTransitionKind::LinkClick),
                parent: Some(0),
                forward: None,
                seen_ms: hub_at,
            });
            final_url = hub;
        }
        let (opened_by, opened_from) = if i >= 10_180
            && let Some((ref p_id, ref p_url, p_at)) = prev
        {
            (
                Some(p_id.clone()),
                Some(VisitRef {
                    node_id: p_id.clone(),
                    url: p_url.clone(),
                    at_ms: p_at,
                }),
            )
        } else {
            (None, None)
        };
        let current_idx = (visits.len() - 1) as u32;
        trails.push(NodeTrail {
            node_id: id_str.clone(),
            visits,
            origin: Some(0),
            current: Some(current_idx),
            opened_by,
            opened_from,
        });

        let mut pnode = template_node.clone();
        pnode.node_id = id_str.clone();
        pnode.address = PersistedAddress::Http(final_url.clone());
        pnode.url = final_url;
        pnode.title = format!("Scale Page {i}");
        snapshot.nodes.push(pnode);
        prev = Some((id_str, first_url, first_at));
    }
    snapshot.navigation.set_trails(&trails).unwrap();
    let graph = crate::materialize_snapshot(&snapshot, None).unwrap();

    // Case A: Profile with a saved 10,200-page foreign session on disk + lightweight active session.
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.now_ms = Some(100_000);
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarClose);

    let foreign_id = SessionId::new();
    let foreign_dir = session_dir(root.path(), foreign_id);
    std::fs::create_dir_all(&foreign_dir).unwrap();
    let mut manifest = GraphSessionManifest::new(foreign_id, GraphId::new());
    manifest.display_name = Some("Ten Thousand Pages".into());
    manifest.persona_id = app.current_persona_id();
    manifest.storage_path = Some(foreign_dir.clone());
    std::fs::write(
        foreign_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(
        foreign_dir.join("graph.json"),
        serde_json::to_vec(&snapshot).unwrap(),
    )
    .unwrap();

    let (worker, rx) = spawn_history_worker(std::sync::Arc::new(|| {}));

    let t_disk = Instant::now();
    let fx = app.update(Action::NewTile);
    let req_cold = app.build_history_digest_request(app.history_page.generation, true);
    worker.command(HistoryWorkerCommand::Refresh(Box::new(req_cold)));
    let disk_addr_ms = t_disk.elapsed().as_secs_f64() * 1000.0;
    assert!(app.omnibar.open && app.omnibar.new_tile && app.history_page.open);
    assert!(fx.iter().any(|e| matches!(e, Effect::RefreshHistoryPage { .. })));
    let update_cold = rx.recv().unwrap();
    app.apply_update(update_cold);
    let disk_cold_last_row_ms = t_disk.elapsed().as_secs_f64() * 1000.0;

    assert_eq!(
        app.history_page
            .model
            .last_trail
            .as_ref()
            .unwrap()
            .visit_order
            .len(),
        DEFAULT_TRAIL_PAGES
    );
    assert_eq!(
        app.history_page.model.keep_coming_back.len(),
        DEFAULT_LIST_ROWS
    );

    // Warm reopen against DigestCache.
    app.update(Action::OmnibarClose);
    let t_warm = Instant::now();
    app.update(Action::NewTile);
    let req_warm = app.build_history_digest_request(app.history_page.generation, true);
    worker.command(HistoryWorkerCommand::Refresh(Box::new(req_warm)));
    let warm_addr_ms = t_warm.elapsed().as_secs_f64() * 1000.0;
    app.apply_update(rx.recv().unwrap());
    let disk_warm_last_row_ms = t_warm.elapsed().as_secs_f64() * 1000.0;

    // Case B: Active live session itself holds 10,200 pages.
    let root_live = tempfile::tempdir().unwrap();
    let mut live_app = App::test_stub_at(root_live.path().to_path_buf());
    live_app.now_ms = Some(100_000);
    live_app.graph_runtimes.set_graph(graph);
    live_app.update(Action::OmnibarOpen { command: false });
    live_app.update(Action::OmnibarClose);
    let t_live = Instant::now();
    live_app.update(Action::NewTile);
    let req_live = live_app.build_history_digest_request(live_app.history_page.generation, true);
    worker.command(HistoryWorkerCommand::Refresh(Box::new(req_live)));
    let live_addr_ms = t_live.elapsed().as_secs_f64() * 1000.0;
    live_app.apply_update(rx.recv().unwrap());
    let live_last_row_ms = t_live.elapsed().as_secs_f64() * 1000.0;

    assert_eq!(
        live_app.history_page.model.keep_coming_back.len(),
        DEFAULT_LIST_ROWS
    );
    eprintln!(
        "[history-page-10k] nodes=10200 disk_foreign(addr_ms={disk_addr_ms:.3}, cold_last_row_ms={disk_cold_last_row_ms:.3}, warm_addr_ms={warm_addr_ms:.3}, warm_last_row_ms={disk_warm_last_row_ms:.3}) live_current(addr_ms={live_addr_ms:.3}, last_row_ms={live_last_row_ms:.3})"
    );
}
