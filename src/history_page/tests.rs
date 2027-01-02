use std::collections::BTreeMap;
use std::path::Path;

use kernel::geometry::PortablePoint;
use kernel::graph::apply::{GraphDelta, GraphDeltaResult, add_node, apply_graph_delta};
use kernel::graph::{Graph, NodeHistoryTransitionKind, NodeKey};
use pandect::{Author, GraphSessionManifest, HistorySessions, NewTileOpens, PersonaId, TrashMark};
use uuid::Uuid;

use super::forgotten::ForgottenSites;
use super::reader::DigestCache;
use super::*;
use crate::action::{Action, Effect};
use crate::app::App;
use crate::panes::{ActivityPlacement, GraphId, SessionId, kind};
use crate::session::{session_dir, sessions_root};
use crate::surface::FocusTarget;

fn snapshot_dir_bytes(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && let Ok(bytes) = std::fs::read(&path)
        {
            files.insert(name.to_owned(), bytes);
        }
    }
    files
}

fn write_foreign_session(
    data_root: &Path,
    name: Option<&str>,
    persona: PersonaId,
    trashed: bool,
    graph: Option<&Graph>,
    corrupt_graph: bool,
) -> SessionId {
    let session_id = SessionId::new();
    let graph_id = GraphId::new();
    let dir = session_dir(data_root, session_id);
    std::fs::create_dir_all(&dir).unwrap();
    let mut manifest = GraphSessionManifest::new(session_id, graph_id);
    manifest.display_name = name.map(str::to_owned);
    manifest.persona_id = persona;
    manifest.storage_path = Some(dir.clone());
    if trashed {
        manifest.trashed = Some(TrashMark {
            by: Author::user(),
            at: std::time::SystemTime::now(),
        });
    }
    let manifest_json = serde_json::to_vec_pretty(&manifest).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest_json).unwrap();
    if corrupt_graph {
        std::fs::write(dir.join("graph.json"), b"{damaged-json").unwrap();
    } else if let Some(g) = graph {
        crate::session_graph_file::save(&dir.join("graph.json"), g).unwrap();
    }
    session_id
}

fn add_visited(graph: &mut Graph, id: Uuid, url: &str, title: Option<&str>, at_ms: u64) -> NodeKey {
    let key = add_node(graph, Some(id), url.to_owned(), PortablePoint::zero());
    nav_at(graph, id, url, NodeHistoryTransitionKind::UrlTyped, at_ms);
    if let Some(t) = title {
        apply_graph_delta(graph, GraphDelta::SetNodeTitle { key, title: t.into() });
    }
    key
}

fn nav_at(graph: &mut Graph, id: Uuid, url: &str, kind: NodeHistoryTransitionKind, at_ms: u64) {
    apply_graph_delta(
        graph,
        GraphDelta::ReplayNavigateNodeById {
            node_id: id,
            url: url.to_owned(),
            transition: kind,
            timestamp_ms: at_ms,
            last_session_visited: 1,
        },
    );
}

fn spawn_child_at(
    graph: &mut Graph,
    parent_id: Uuid,
    child_id: Uuid,
    url: &str,
    title: Option<&str>,
    at_ms: u64,
) -> NodeKey {
    let key = add_node(graph, Some(child_id), url.to_owned(), PortablePoint::zero());
    apply_graph_delta(graph, GraphDelta::ReplayBranchHistoryByIds { child_id, parent_id });
    nav_at(graph, child_id, url, NodeHistoryTransitionKind::LinkClick, at_ms);
    if let Some(t) = title {
        apply_graph_delta(graph, GraphDelta::SetNodeTitle { key, title: t.into() });
    }
    key
}

#[test]
fn ctrl_t_and_escape_leave_graph_layout_focus_selection_and_saved_session_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.update(Action::OpenAddress("mere://notes/one".into()));
    app.update(Action::OpenInWorkbench);
    let sdir = app.session_dir();
    std::fs::create_dir_all(&sdir).unwrap();
    crate::session_graph_file::save(&sdir.join("graph.json"), app.graph_runtimes.graph()).unwrap();
    app.reading.save(&sdir).unwrap();

    let graph_before = serde_json::to_value(app.graph_runtimes.graph().to_snapshot_at(0)).unwrap();
    let layout_before = app.frisket.clone();
    let focus_before = app.focus;
    let active_pane_before = app.active_pane;
    let selected_before = app.graph_runtimes.focused_member();
    let workbench_before = app
        .active_workbench()
        .map(|w| w.open_members())
        .unwrap_or_default();
    let transcript_before = app.shell_transcript().entries().count();
    let disk_before = snapshot_dir_bytes(&sdir);

    let open_effects = app.update(Action::NewTile);
    assert!(app.history_page.open);
    assert!(app.omnibar.open && app.omnibar.new_tile);
    assert!(!open_effects.iter().any(|fx| matches!(
        fx,
        Effect::FetchPage { .. }
            | Effect::FetchFavicon { .. }
            | Effect::SpawnContent { .. }
            | Effect::SaveSession
            | Effect::SaveReadingPreferences
    )));

    let close_effects = app.update(Action::OmnibarClose);
    assert!(!app.history_page.open);
    assert!(!app.omnibar.open);
    assert!(!close_effects.iter().any(|fx| matches!(
        fx,
        Effect::SaveSession | Effect::SaveReadingPreferences | Effect::FetchPage { .. }
    )));

    let graph_after = serde_json::to_value(app.graph_runtimes.graph().to_snapshot_at(0)).unwrap();
    assert_eq!(graph_after, graph_before);
    assert_eq!(app.frisket, layout_before);
    assert_eq!(app.focus, focus_before);
    assert_eq!(app.active_pane, active_pane_before);
    assert_eq!(app.graph_runtimes.focused_member(), selected_before);
    assert_eq!(
        app.active_workbench()
            .map(|w| w.open_members())
            .unwrap_or_default(),
        workbench_before
    );
    assert_eq!(app.shell_transcript().entries().count(), transcript_before);
    assert_eq!(snapshot_dir_bytes(&sdir), disk_before);
}

#[test]
fn repeated_ctrl_t_refocuses_address_bar_and_all_sections_off_is_blank_with_ctrl_l() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.update(Action::OpenAddress("mere://notes/alpha".into()));
    let mut cache = DigestCache::default();

    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);
    app.update(Action::HistoryPage(HistoryPageAction::StepFocus(1)));
    assert_eq!(app.history_page.focused_control, Some(0));

    // Pressing Ctrl+T while open focuses the address bar again.
    app.update(Action::NewTile);
    assert!(app.history_page.open);
    assert_eq!(app.history_page.focused_control, None);
    assert!(app.omnibar.open && app.omnibar.new_tile);
    assert_eq!(app.focus, FocusTarget::Chrome);
    app.update(Action::OmnibarClose);

    // All four switches off: blank page, no Omnibar until Ctrl+L.
    let mut chrome = app.shell_chrome_config().clone();
    chrome.history_page.address_bar = false;
    chrome.history_page.last_trail = false;
    chrome.history_page.unfinished = false;
    chrome.history_page.keep_coming_back = false;
    app.set_shell_chrome_config(chrome);

    let prior_focus = app.focus;
    app.update(Action::NewTile);
    assert!(app.history_page.open);
    assert!(!app.omnibar.open);
    assert!(
        app.history_page
            .model
            .interactive_actions(&app.effective_history_config())
            .is_empty()
    );

    // Ctrl+L still opens the Omnibar while the blank history page is up.
    app.update(Action::OmnibarOpen { command: false });
    assert!(app.omnibar.open);
    app.update(Action::OmnibarClose);
    assert!(!app.history_page.open && !app.omnibar.open);
    assert_eq!(app.focus, prior_focus);

    // Setting Ctrl+T to AddressBar restores address-bar-only behavior.
    let mut chrome = app.shell_chrome_config().clone();
    chrome.history_page.open = NewTileOpens::AddressBar;
    chrome.history_page.address_bar = true;
    app.set_shell_chrome_config(chrome);
    app.update(Action::NewTile);
    assert!(!app.history_page.open && app.omnibar.open && app.omnibar.new_tile);
}

#[test]
fn read_pane_and_workspace_overlay_placement_and_scope_switch_share_setting() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    // Default layout starts on Map (Orrery) with no visible Read pane.
    assert_eq!(app.history_page_read_pane(), None);
    let layout_on_map = app.frisket.clone();
    app.update(Action::NewTile);
    assert_eq!(app.history_page_read_pane(), None);
    assert_eq!(app.frisket, layout_on_map, "overlay mode never mutates workspace layout");

    let fx = app.update(Action::HistoryPage(HistoryPageAction::SetSessions(
        HistorySessions::Current,
    )));
    assert_eq!(
        app.shell_chrome_config().history_page.sessions,
        HistorySessions::Current
    );
    assert!(fx.contains(&Effect::SetHistoryPageSessions(HistorySessions::Current)));
    app.update(Action::OmnibarClose);

    // Switch base activity to Read (Workbench): history page now mounts in that Read pane.
    app.update(Action::Activity(kind::WORKBENCH.into(), ActivityPlacement::Base));
    let read_pane = app.active_pane.unwrap();
    assert_eq!(app.history_page_read_pane(), Some(read_pane));
}

#[test]
fn trail_branches_within_a_page_and_exposes_screen_reader_visit_order() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    let mut graph = Graph::new();
    let id = Uuid::from_u128(0xabc1);
    add_visited(&mut graph, id, "https://docs.test/start", Some("Branching Guide"), 500);
    nav_at(&mut graph, id, "https://docs.test/left", NodeHistoryTransitionKind::LinkClick, 1_000);
    assert!(matches!(
        apply_graph_delta(
            &mut graph,
            GraphDelta::ReplayNodeHistoryBackById {
                node_id: id,
                timestamp_ms: 2_000,
            },
        ),
        GraphDeltaResult::HistoryStepped(Some(ref u)) if u == "https://docs.test/start"
    ));
    nav_at(&mut graph, id, "https://docs.test/right", NodeHistoryTransitionKind::LinkClick, 3_000);
    app.graph_runtimes.set_graph(graph);

    let mut cache = DigestCache::default();
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);

    let trail = app
        .history_page
        .model
        .last_trail
        .as_ref()
        .expect("branching trail");
    assert_eq!(trail.hidden_earlier, 0);
    assert_eq!(trail.columns.len(), 2);
    assert_eq!(trail.columns[0].len(), 1);
    assert_eq!(trail.columns[0][0].url, "https://docs.test/start");
    assert_eq!(trail.columns[1].len(), 2, "two branches stacked in column 1");
    assert_eq!(trail.columns[1][0].url, "https://docs.test/left");
    assert!(!trail.columns[1][0].is_current);
    assert_eq!(trail.columns[1][1].url, "https://docs.test/right");
    assert!(trail.columns[1][1].is_current);

    assert_eq!(trail.visit_order.len(), 3);
    assert!(trail.visit_order[1].accessible_label().contains("from docs.test/start"));
    assert!(trail.visit_order[2].accessible_label().contains("(current page)"));
    assert!(trail.visit_order[2].accessible_label().contains("from docs.test/start"));
    assert_eq!(site_label("https://www.iana.org/help"), "iana.org");
    assert_eq!(fallback_title("https://www.iana.org/help"), "www.iana.org/help");
}

#[test]
fn trail_crosses_two_pages_via_opened_from_and_trims_when_over_limit() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    let mut graph = Graph::new();
    let mut prev_id = None;
    for step in 0..15u64 {
        let id = Uuid::from_u128(0x2000 + u128::from(step));
        let url = format!("https://chain.test/step-{step}");
        let title = format!("Step {step}");
        match prev_id {
            None => {
                add_visited(&mut graph, id, &url, Some(&title), 900);
            },
            Some(parent_id) => {
                spawn_child_at(&mut graph, parent_id, id, &url, Some(&title), 1_000 + step * 100);
            },
        }
        prev_id = Some(id);
    }
    app.graph_runtimes.set_graph(graph);

    let mut chrome = app.shell_chrome_config().clone();
    chrome.history_page.trail_pages = Some(12);
    app.set_shell_chrome_config(chrome);

    let mut cache = DigestCache::default();
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);

    let trail = app
        .history_page
        .model
        .last_trail
        .as_ref()
        .expect("cross-page trail");
    assert_eq!(trail.hidden_earlier, 3, "15 steps trimmed to newest 12 hides 3 earlier pages");
    assert_eq!(trail.visit_order.len(), 12);
    assert_eq!(trail.columns.len(), 12);
    assert_eq!(trail.visit_order.first().unwrap().title, "Step 3");
    let newest = trail.visit_order.last().unwrap();
    assert_eq!(newest.title, "Step 14");
    assert!(newest.is_current);
    assert_eq!(newest.came_from.as_deref(), Some("Step 13"));
}

#[test]
fn frecency_groups_across_sessions_and_respects_persona_trash_removal_forget_and_damage() {
    let root = tempfile::tempdir().unwrap();
    let _ = std::fs::create_dir_all(sessions_root(root.path()));
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.now_ms = Some(100_000);
    let active_persona = app.current_persona_id();

    // Build current session with a recurring page, a deleted page, a forgotten page, and a newer trail page.
    let mut current_graph = Graph::new();
    add_visited(
        &mut current_graph,
        Uuid::from_u128(0x3001),
        "https://handbook.test/guide",
        Some("Field Handbook"),
        20_000,
    );
    add_visited(
        &mut current_graph,
        Uuid::from_u128(0x3002),
        "https://solo.test/once",
        Some("Solo Page"),
        25_000,
    );
    add_visited(
        &mut current_graph,
        Uuid::from_u128(0x3003),
        "https://forgotten.test/secret",
        None,
        30_000,
    );
    let deleted_key = add_visited(
        &mut current_graph,
        Uuid::from_u128(0x3004),
        "https://deleted.test/gone",
        None,
        35_000,
    );
    assert!(matches!(
        apply_graph_delta(&mut current_graph, GraphDelta::RemoveNode { key: deleted_key }),
        GraphDeltaResult::NodeRemoved(true)
    ));

    // Newest visit in scope (at 90_000) so it becomes Last trail and leaves the others for Keep coming back to.
    let latest_parent_id = Uuid::from_u128(0x3005);
    add_visited(
        &mut current_graph,
        latest_parent_id,
        "https://latest.test/root",
        None,
        85_000,
    );
    spawn_child_at(
        &mut current_graph,
        latest_parent_id,
        Uuid::from_u128(0x3006),
        "https://latest.test/leaf",
        None,
        90_000,
    );
    app.graph_runtimes.set_graph(current_graph);

    // Forget https://forgotten.test at t = u64::MAX so all prior visits are forgotten.
    ForgottenSites::record_forget(root.path(), "https://forgotten.test/secret", u64::MAX);

    // Foreign session 1 (same persona, live): visits https://handbook.test/guide multiple times + unique foreign page.
    let mut foreign_graph = Graph::new();
    let f_shared_id = Uuid::from_u128(0x4001);
    add_visited(
        &mut foreign_graph,
        f_shared_id,
        "https://handbook.test/guide",
        Some("Field Handbook"),
        40_000,
    );
    nav_at(
        &mut foreign_graph,
        f_shared_id,
        "https://handbook.test/other",
        NodeHistoryTransitionKind::LinkClick,
        50_000,
    );
    nav_at(
        &mut foreign_graph,
        f_shared_id,
        "https://handbook.test/guide",
        NodeHistoryTransitionKind::LinkClick,
        60_000,
    );
    add_visited(
        &mut foreign_graph,
        Uuid::from_u128(0x4002),
        "https://archive.test/paper",
        Some("Archive Paper"),
        65_000,
    );
    let foreign_id = write_foreign_session(
        root.path(),
        Some("Winter Research"),
        active_persona,
        false,
        Some(&foreign_graph),
        false,
    );

    // Foreign session 2: trashed -> must be excluded.
    let mut trashed_graph = Graph::new();
    add_visited(
        &mut trashed_graph,
        Uuid::from_u128(0x5001),
        "https://trashed.test/page",
        None,
        70_000,
    );
    write_foreign_session(
        root.path(),
        Some("Trashed"),
        active_persona,
        true,
        Some(&trashed_graph),
        false,
    );

    // Foreign session 3: different persona -> must be excluded.
    let mut other_persona_graph = Graph::new();
    add_visited(
        &mut other_persona_graph,
        Uuid::from_u128(0x6001),
        "https://other-persona.test/page",
        None,
        75_000,
    );
    write_foreign_session(
        root.path(),
        Some("Other Persona"),
        PersonaId::new(),
        false,
        Some(&other_persona_graph),
        false,
    );

    // Foreign sessions 4 & 5: damaged graph.json -> skipped and counted.
    write_foreign_session(root.path(), Some("Broken 1"), active_persona, false, None, true);
    write_foreign_session(root.path(), Some("Broken 2"), active_persona, false, None, true);

    let mut cache = DigestCache::default();
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);

    let model = &app.history_page.model;
    assert_eq!(model.unreadable_sessions, 2);
    assert_eq!(
        model.unreadable_notice().as_deref(),
        Some("2 sessions could not be read")
    );

    let urls: Vec<&str> = model
        .keep_coming_back
        .iter()
        .map(|r| r.url.as_str())
        .collect();
    assert!(
        !urls.contains(&"https://latest.test/root") && !urls.contains(&"https://latest.test/leaf"),
        "pages shown in last trail are omitted from Keep coming back to"
    );
    assert!(!urls.contains(&"https://trashed.test/page"));
    assert!(!urls.contains(&"https://other-persona.test/page"));
    assert!(!urls.contains(&"https://deleted.test/gone"));
    assert!(!urls.contains(&"https://forgotten.test/secret"));

    // Shared address across two sessions ranks above single-visit page.
    let shared_row = model
        .keep_coming_back
        .iter()
        .find(|r| r.url == "https://handbook.test/guide")
        .expect("shared recurring row");
    let solo_row = model
        .keep_coming_back
        .iter()
        .find(|r| r.url == "https://solo.test/once")
        .expect("solo row");
    assert!(shared_row.score > solo_row.score);

    let foreign_row = model
        .keep_coming_back
        .iter()
        .find(|r| r.url == "https://archive.test/paper")
        .expect("foreign recurring row");
    assert_eq!(
        foreign_row.foreign_session,
        Some((foreign_id, "Winter Research".into()))
    );

    // Narrowing scope to This session drops foreign rows and foreign unreadable count.
    app.update(Action::HistoryPage(HistoryPageAction::SetSessions(
        HistorySessions::Current,
    )));
    app.compute_history_page_now(&mut cache);
    assert_eq!(app.history_page.model.unreadable_sessions, 0);
    assert!(
        app.history_page
            .model
            .keep_coming_back
            .iter()
            .all(|r| r.url != "https://archive.test/paper")
    );

    // Choosing a row opens it in a new tile of the current session and closes the history page.
    let before_count = app.graph_runtimes.graph().node_count();
    app.update(Action::HistoryPage(HistoryPageAction::OpenAddress(
        "https://archive.test/paper".into(),
    )));
    assert!(!app.history_page.open && !app.omnibar.open);
    assert_eq!(app.graph_runtimes.graph().node_count(), before_count + 1);
    assert!(
        app.active_workbench()
            .is_some_and(|w| !w.open_members().is_empty()),
        "opened in a Read tile of the current session"
    );
}

#[test]
fn synced_access_history_node_facets_fold_into_frecency_without_double_counting() {
    use incipit_session::access::{AccessContext, record_access};

    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.now_ms = Some(50_000);
    let mut graph = Graph::new();
    let synced = add_node(&mut graph, Some(Uuid::from_u128(0x7001)), "https://synced.test/doc".into(), PortablePoint::zero());
    for at_ms in [10_000, 20_000, 30_000] {
        record_access(&mut graph, synced, &AccessContext { persona: "p".into(), device: "d".into(), at_ms }, "turnstone").unwrap();
    }
    add_visited(&mut graph, Uuid::from_u128(0x7002), "https://trail.test/latest", None, 40_000);
    app.graph_runtimes.set_graph(graph);

    let mut cache = DigestCache::default();
    app.update(Action::NewTile);
    app.compute_history_page_now(&mut cache);
    assert_eq!(app.history_page.model.keep_coming_back.len(), 1);
    assert_eq!(app.history_page.model.keep_coming_back[0].url, "https://synced.test/doc");
    assert_eq!(app.history_page.model.keep_coming_back[0].title, "synced.test/doc");
}
