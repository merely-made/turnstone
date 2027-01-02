use super::*;
use crate::action::Action;
use crate::content::{ContentFacts, ContentLane};
use crate::panes::named::history::menu::Direction;
use crate::reading_view::ReadingState;

fn fixture() -> (App, ReadTarget, ReadTarget) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://live.test/a".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(member));
    let facts = ContentFacts {
        engine: inker::routing::ENGINE_SCRYING_WEB.into(),
        lane: ContentLane::Surface,
        structure: None,
        lineage: None,
        capabilities: Default::default(),
    };
    app.content.note_live(member, Some(facts.clone()));
    let source = app.focused_read_target().unwrap();
    app.update(Action::DuplicateView);
    let second = app.focused_read_target().unwrap();
    app.content.note_live(second.id(), Some(facts));
    (app, source, second)
}

fn commit(app: &mut App, view: Uuid, path: &str) {
    app.update(Action::ContentNavigationCommitted {
        member: view,
        url: format!("https://live.test/{path}"),
    });
}

#[test]
fn one_live_view_can_follow_a_link_and_return_without_mutating_its_peer() {
    let (mut app, source, second) = fixture();
    let count = app.graph_runtimes.graph().node_count();
    assert_eq!(
        app.content.live_nodes().collect::<Vec<_>>(),
        vec![source.member]
    );
    assert_eq!(app.focused_surface_session(source.member), second.id());
    commit(&mut app, second.id(), "b");
    let current = app.live_document(second);
    assert_ne!(current, source.member);
    assert_eq!(app.graph_runtimes.graph().node_count(), count + 1);
    assert_eq!(
        app.browser_command_target(),
        Some((current, "https://live.test/b".into()))
    );
    assert_eq!(app.live_document(source), source.member);
    assert_eq!(
        app.graph_runtimes
            .graph()
            .get_node_by_id(source.member)
            .unwrap()
            .1
            .url(),
        "https://live.test/a"
    );
    assert!(app.focused_can_back());
    assert!(
        app.update(Action::NavBack)
            .contains(&Effect::ControlContent {
                node: second.id(),
                control: ContentControl::Back,
            })
    );
    assert!(app.content.surface_traversal_pending(second.id()));
    assert!(!app.content.surface_traversal_pending(source.member));
    commit(&mut app, second.id(), "a");
    assert_eq!(app.live_document(second), source.member);
    assert!(app.focused_can_forward());
    assert!(
        app.update(Action::NavForward)
            .contains(&Effect::ControlContent {
                node: second.id(),
                control: ContentControl::Forward,
            })
    );
    commit(&mut app, second.id(), "b");
    assert_eq!(app.live_document(second), current);
    app.update(Action::WorkbenchActivate(source.id()));
    assert_eq!(app.browser_command_target().unwrap().0, source.member);
    assert!(!app.focused_can_back());
    commit(&mut app, source.id(), "b");
    assert_eq!(app.live_document(source), current);
    assert_eq!(app.graph_runtimes.graph().node_count(), count + 1);
    commit(&mut app, source.id(), "c");
    assert_ne!(app.live_document(source), current);
    assert_eq!(app.live_document(second), current);
}

#[test]
fn current_page_follows_the_duplicate_without_selecting_it_or_moving_the_camera() {
    let (mut app, source, second) = fixture();
    let graph = app.graph_for_pane(source.pane).unwrap();
    let map = app.default_graph_pane();
    assert_eq!(app.current_page(graph), Some(source.member));
    assert_eq!(app.current_page(crate::panes::GraphId::nil()), None);
    commit(&mut app, second.id(), "b");
    let page = app.live_document(second);
    let before = app.graph_runtimes.canvas(graph).unwrap();
    let selected = before.selected_members();
    let camera = before.camera();
    assert_eq!(app.current_page(graph), Some(page));
    app.update(Action::FocusMap);
    assert_eq!(app.focused_graph_pane(), Some(map));
    assert_eq!(app.current_page(graph), Some(page));
    let after = app.graph_runtimes.canvas(graph).unwrap();
    assert_eq!(after.selected_members(), selected);
    assert_eq!(after.camera().offset, camera.offset);
    assert_eq!(after.camera().zoom, camera.zoom);
    app.update(Action::WorkbenchActivate(second.id()));
    app.update(Action::NavBack);
    commit(&mut app, second.id(), "a");
    assert_eq!(app.current_page(graph), Some(source.member));
    app.update(Action::NavForward);
    commit(&mut app, second.id(), "b");
    assert_eq!(app.current_page(graph), Some(page));
    app.update(Action::CloseWorkbenchTile);
    assert_eq!(app.current_page(graph), Some(source.member));
    app.update(Action::CloseWorkbenchTile);
    assert_eq!(app.current_page(graph), None);
}

#[test]
fn current_page_and_map_selection_are_distinct_in_the_bound_roster() {
    use crate::panes::{PaneKindId, kind, roster::RosterState};

    let (mut app, source, second) = fixture();
    let graph = app.graph_for_pane(source.pane).unwrap();
    let map = app.default_graph_pane();
    commit(&mut app, second.id(), "b");
    let page = app.live_document(second);
    app.graph_pane_select_member(map, source.member);
    app.publish_member_context(second.pane, Some(page));
    app.update(Action::SummonPane(PaneKindId::new(kind::ROSTER)));
    let roster = app.frisket.pane_for_kind(kind::ROSTER).unwrap();
    let selected = |app: &App| {
        let mut state = RosterState::new(());
        crate::roster_view::with_roster_input(app, roster, |input, _| {
            state.sync(input, 512.0, 600.0);
        });
        state.selected_nodes()
    };
    assert_eq!(app.current_page(graph), Some(page));
    assert_eq!(selected(&app), [source.member]);
    app.update(Action::FocusMap);
    assert_eq!(selected(&app), [source.member]);
    app.with_graph_pane(map, |canvas| {
        canvas.set_selected_members(&[source.member, page])
    });
    let both = selected(&app);
    assert_eq!(both.len(), 2);
    assert!(both.contains(&page) && both.contains(&source.member));
    app.with_graph_pane(map, |canvas| canvas.set_selected_members(&[]));
    assert!(selected(&app).is_empty());
    assert_eq!(app.current_page(graph), Some(page));
    app.update(Action::SetWorkspaceMap(true));
    assert_eq!(selected(&app), [page]);
    assert_eq!(app.graph_pane_focused_member(map), Some(page));
}

#[test]
fn live_view_restores_its_own_cursor_and_reload_address() {
    let (mut app, source, second) = fixture();
    commit(&mut app, second.id(), "b");
    let current = app.live_document(second);
    let temp = tempfile::tempdir().unwrap();
    app.reading.save(temp.path()).unwrap();
    app.reading = ReadingState::load(temp.path());
    assert!(app.reading.load_error.is_none());
    assert_eq!(app.live_document(second), current);
    assert_eq!(app.live_document(source), source.member);
    assert_eq!(
        app.live_start(second.member, second.id()).unwrap().address,
        "https://live.test/b"
    );
    assert!(
        app.live_step(second.id(), true)
            .contains(&Effect::ControlContent {
                node: second.id(),
                control: ContentControl::Navigate("https://live.test/a".into()),
            })
    );
    commit(&mut app, second.id(), "a");
    assert_eq!(app.live_document(second), source.member);
    assert_eq!(app.live_can_step(second.id(), false), Some(true));
}

#[test]
fn duplicate_of_a_live_duplicate_inherits_the_passage_and_forks_its_cursor() {
    let (mut app, source, second) = fixture();
    commit(&mut app, second.id(), "b");
    app.update(Action::DuplicateView);
    let third = app.focused_read_target().unwrap();
    let facts = app.content.facts(source.id()).cloned();
    app.content.note_live(third.id(), facts);
    assert_ne!(second.id(), third.id());
    assert_eq!(app.live_document(third), app.live_document(second));
    assert!(app.focused_can_back());
    assert!(app.live_view_open(source.id(), third.id()));
    assert!(
        app.live_step(third.id(), true)
            .contains(&Effect::ControlContent {
                node: third.id(),
                control: ContentControl::Navigate("https://live.test/a".into()),
            })
    );
    commit(&mut app, third.id(), "a");
    assert_ne!(app.live_document(third), app.live_document(second));
    assert_eq!(app.live_document(third), source.id());
    app.close_reading_view(third);
    assert!(!app.live_view_open(source.id(), third.id()));
    assert!(app.live_view_open(source.id(), second.id()));
}

#[test]
fn named_live_destination_restores_with_or_without_a_producer() {
    let (mut app, source, second) = fixture();
    commit(&mut app, second.id(), "b");
    let b = app.live_document(second);
    let effects = app.restore_live_document(second.id(), source.member, source.member);
    assert!(effects.contains(&Effect::ControlContent {
        node: second.id(),
        control: ContentControl::Navigate("https://live.test/a".into()),
    }));
    assert_eq!(app.live_document(second), source.member);
    app.content.note_closed(second.id());
    let effects = app.restore_live_document(second.id(), source.member, b);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ControlContent { .. }))
    );
    assert_eq!(app.live_document(second), b);
    assert_eq!(
        app.live_restart(source.member, second.id()).as_deref(),
        Some("https://live.test/b")
    );
    assert_eq!(app.live_document(source), source.member);
}

#[test]
fn first_live_duplicate_keeps_existing_node_history_on_both_sides() {
    let (mut app, source, _) = fixture();
    app.reading.pages = Default::default();
    app.update(Action::WorkbenchActivate(source.id()));
    commit(&mut app, source.id(), "b");
    commit(&mut app, source.id(), "c");
    app.nav_back();
    commit(&mut app, source.id(), "b");
    app.update(Action::DuplicateView);
    let view = app.focused_read_target().unwrap().id();
    assert_eq!(app.live_can_step(view, true), Some(true));
    assert_eq!(app.live_can_step(view, false), Some(true));
}

#[test]
fn live_view_restored_without_personal_state_keeps_origin_immutable() {
    let (mut app, source, second) = fixture();
    app.reading.pages = Default::default();
    app.restore_live_document(second.id(), source.member, source.member);
    commit(&mut app, source.id(), "b");
    assert_ne!(app.live_document(source), source.member);
    assert_eq!(app.live_document(second), source.member);
    assert_eq!(
        app.live_start(source.member, second.id()).unwrap().address,
        "https://live.test/a"
    );
}

#[test]
fn missing_native_history_loads_the_recorded_address_in_the_same_showing() {
    let (mut app, source, second) = fixture();
    commit(&mut app, second.id(), "b");
    app.live_step(second.id(), true);
    assert_eq!(app.missing_native_step(source.id(), true), None);
    assert_eq!(
        app.missing_native_step(second.id(), true).as_deref(),
        Some("https://live.test/a")
    );
    commit(&mut app, second.id(), "a");
    assert!(
        app.live_step(second.id(), false)
            .contains(&Effect::ControlContent {
                node: second.id(),
                control: ContentControl::Navigate("https://live.test/b".into()),
            })
    );
}

#[test]
fn back_menu_jumps_only_the_chosen_showing_and_waits_for_one_commit() {
    let (mut app, peer, target) = fixture();
    let view = target.id();
    for path in ["b", "c", "d"] {
        commit(&mut app, view, path);
    }
    let before = app.live_document(target);
    let rows = app.history_stops(Direction::Back);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[2].title, "https://live.test/a");
    let effects = app.update(Action::HistoryTo(rows[2].clone()));
    assert_eq!(
        effects
            .iter()
            .filter(|e| matches!(e, Effect::ControlContent { .. }))
            .count(),
        1
    );
    assert!(effects.contains(&Effect::ControlContent {
        node: view,
        control: ContentControl::Navigate(rows[2].title.clone())
    }));
    assert_eq!(app.live_document(target), before);
    assert!(app.content.surface_traversal_pending(view));
    assert!(app.history_stops(Direction::Back).is_empty());
    assert_eq!(
        app.update(Action::HistoryTo(rows[1].clone())),
        vec![Effect::Redraw]
    );
    commit(&mut app, view, "a");
    assert!(app.history_addresses(view, Direction::Back).is_empty());
    assert!(
        app.update(Action::NavForward)
            .contains(&Effect::ControlContent {
                node: view,
                control: ContentControl::Navigate("https://live.test/b".into())
            })
    );
    commit(&mut app, view, "b");
    assert_eq!(app.live_document(peer), peer.member);
    assert_ne!(app.live_document(target), peer.member);
}

#[test]
fn back_menu_repeated_live_address_moves_the_cursor_without_fetching() {
    let (mut app, source, target) = fixture();
    let view = target.id();
    for path in ["b", "c", "a"] {
        commit(&mut app, view, path);
    }
    let rows = app.history_stops(Direction::Back);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.last().unwrap().title, "https://live.test/a");
    let effects = app.update(Action::HistoryTo(rows.last().unwrap().clone()));
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::ControlContent { .. }))
    );
    assert!(!app.content.surface_traversal_pending(view));
    assert_eq!(app.live_document(target), source.member);
    assert!(app.history_addresses(view, Direction::Back).is_empty());
    assert!(
        app.update(Action::NavForward)
            .contains(&Effect::ControlContent {
                node: view,
                control: ContentControl::Navigate("https://live.test/b".into())
            })
    );
}

#[test]
fn forward_menu_sends_one_navigation_and_does_not_move_before_commit() {
    let (mut app, peer, target) = fixture();
    let view = target.id();
    for path in ["b", "c", "d"] {
        commit(&mut app, view, path);
    }
    let back = app.history_stops(Direction::Back);
    app.update(Action::HistoryTo(back[2].clone()));
    commit(&mut app, view, "a");
    let forward = app.history_stops(Direction::Forward);
    assert_eq!(forward.len(), 3);
    assert_eq!(forward[0].title, "https://live.test/b");
    assert_eq!(forward[2].title, "https://live.test/d");
    let effects = app.update(Action::HistoryTo(forward[2].clone()));
    assert_eq!(
        effects
            .iter()
            .filter(|e| matches!(e, Effect::ControlContent { .. }))
            .count(),
        1
    );
    assert!(effects.contains(&Effect::ControlContent {
        node: view,
        control: ContentControl::Navigate(forward[2].title.clone())
    }));
    assert_eq!(app.live_document(target), peer.member);
    assert!(app.content.surface_traversal_pending(view));
    for d in Direction::BOTH {
        assert!(app.history_stops(d).is_empty());
    }
    commit(&mut app, view, "d");
    assert!(app.history_stops(Direction::Forward).is_empty());
    assert_eq!(app.live_document(peer), peer.member);
    assert_eq!(app.history_stops(Direction::Back), back);
    assert!(
        app.update(Action::NavBack)
            .contains(&Effect::ControlContent {
                node: view,
                control: ContentControl::Navigate("https://live.test/c".into())
            })
    );
}
