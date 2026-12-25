use super::*;
use crate::action::Action;
use crate::panes::PaneContent;
use browsing::outgoing;
use kernel::graph::{CapturedDelta, replay_captured_deltas_onto};
use serde_json::json;

fn named(name: &str) -> Session {
    Session {
        name: Some(name.into()),
        created_at_ms: 1,
        changed_at_ms: 1,
        parent: None,
    }
}

fn open_app() -> (App, uuid::Uuid, tempfile::TempDir) {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().into());
    app.sessions = crate::session::manifest_store::ManifestStore::with_root(
        crate::session::sessions_root(root.path()),
    );
    let graph = app.graph_runtimes.active_graph();
    let mut manifest = pandect::GraphSessionManifest::new(app.session_id, graph);
    manifest.display_name = Some("Trip".into());
    app.sessions.insert(manifest);
    let page = app.graph_runtimes.active_canvas_mut().visit("mere://read");
    let page = app.graph_runtimes.graph().get_node(page).unwrap().id;
    (app, page, root)
}

#[test]
fn changes_from_another_device_reach_the_open_session_and_keep_what_is_only_here() {
    let (mut app, page, _root) = open_app();
    let state = app.browser.entry(page);
    state.form_draft = Some("unsent".into());
    state.scroll = Some((0.0, 10.0));
    app.refresh_facets();
    let sent = outgoing(app.graph_runtimes.graph(), None, named("Trip")).unwrap();
    let mut now = outgoing(&sent, None, named("Longer trip")).unwrap();
    let edits = vec![
        CapturedDelta::ReplaySetNodeTitleById {
            node_id: page.to_string(),
            title: "Read elsewhere".into(),
        },
        CapturedDelta::ReplaySetNodeFacetById {
            node_id: page.to_string(),
            facet: "web.scroll".into(),
            value_json: json!({ "x": 0.0, "y": 90.0 }).to_string(),
        },
    ];
    replay_captured_deltas_onto(&mut now, edits);

    let effects = app.take_in_session(app.session_id, &sent, &now).unwrap();
    assert_eq!(effects, vec![Effect::SaveSession, Effect::Redraw]);
    app.refresh_facets();
    let graph = app.graph_runtimes.graph();
    assert_eq!(
        graph.get_node_by_id(page).unwrap().1.title,
        "Read elsewhere"
    );
    let state = app.browser.get(page).unwrap();
    assert_eq!(state.scroll, Some((0.0, 90.0)));
    assert_eq!(state.form_draft.as_deref(), Some("unsent"));
    assert_eq!(app.session_label(app.session_id), "Longer trip");
    let saved = outgoing(graph, None, named("Longer trip")).unwrap();
    assert!(
        kernel::graph::difference::difference(&saved, &now)
            .edits
            .is_empty(),
        "the next save sends nothing back"
    );
}

#[test]
fn a_session_from_another_device_is_listed_once_under_its_own_name() {
    let (mut app, _, _root) = open_app();
    let id = SessionId::new();
    for name in ["Abroad", "Renamed"] {
        let session = named(name);
        app.add_found_sessions(vec![Found { id, session }]);
    }
    assert_eq!(app.session_label(id), "Abroad");
    assert_eq!(app.sessions.iter().count(), 2);
}

#[test]
fn the_question_is_shown_once_and_the_answer_goes_to_the_open_session() {
    let (mut app, _, _root) = open_app();
    let session = app.session_id;
    let choices = |app: &App| {
        app.available_actions()
            .into_iter()
            .filter(|(_, action)| matches!(action, Action::KeepSessionVersion(_)))
            .count()
    };
    assert_eq!(choices(&app), 0);
    assert!(app.ask_about_session(SessionId::new()).is_empty());
    app.ask_about_session(session);
    let shown = app.active_pane.and_then(|pane| app.pane_content(pane));
    assert!(matches!(shown, Some(PaneContent::Comms)));
    assert_eq!(choices(&app), 2);
    assert!(app.ask_about_session(session).is_empty());
    let side = Side::Theirs;
    let effects = app.update(Action::KeepSessionVersion(side));
    assert!(effects.contains(&Effect::ChooseSessionVersion { session, side }));
    assert_eq!(choices(&app), 0);
}
