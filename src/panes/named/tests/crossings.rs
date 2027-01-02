use super::*;
use crate::panes::named::history::menu::Direction;
use crate::{
    action::{Action, Effect},
    app::App,
    panes::{ActivityPlacement, PaneId},
    reading_view::{ReadTarget, ReadVisit, ReadingState},
};
use cambium::scope_navigation::{HistoryTarget, ScopeCommand, ScopeDirection};

struct Study {
    root: tempfile::TempDir,
    app: App,
    pane: PaneId,
    members: [Uuid; 5],
}

fn study() -> Study {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(root.path().to_owned());
    let members = ["a", "b", "c", "d", "x"].map(|path| {
        app.graph_runtimes
            .visit(&format!("https://study.test/{path}"));
        app.graph_runtimes.focused_member().unwrap()
    });
    let [a, b, c, _, x] = members;
    app.update(Action::Activity(
        kind::WORKBENCH.into(),
        ActivityPlacement::Base,
    ));
    let pane = app.active_pane.unwrap();
    app.workbench_for_pane_mut(pane)
        .unwrap()
        .open_split(&[b, c]);
    let graph = app.graph_for_pane(pane).unwrap();
    for (target, visits) in [(b, vec![x, b]), (c, vec![a, c])] {
        let trail = app
            .reading
            .trails
            .entry(ReadTarget::primary(pane, target))
            .or_default();
        for member in visits {
            trail.visit(ReadVisit {
                graph,
                member,
                view: None,
            });
        }
    }
    save_notes(&mut app);
    app.workbench_for_pane_mut(pane).unwrap().clear_tiles();
    app.update(Action::ReadGraphMember(a));
    assert_eq!(app.focused_read_target().unwrap().member, a);
    Study {
        root,
        app,
        pane,
        members,
    }
}

fn open(app: &mut App) {
    let effects = app.update(Action::NamedArrangement(Command::Open("Notes".into())));
    assert!(
        effects.contains(&Effect::SaveSession),
        "{:?}",
        app.reading.named.controls(&app.project)
    );
}

#[cfg(feature = "authoring")]
mod notebook;

#[test]
fn doubled_back_wins_over_x_and_direct_history_keeps_the_peer() {
    let Study {
        mut app,
        pane,
        members: [a, b, c, _, x],
        root: _root,
    } = study();
    let peer = ReadTarget::primary(pane, c);
    let other = app.reading.trails[&peer].clone();
    let previous = app.reading.trails[&ReadTarget::primary(pane, b)].clone();
    let anchor = tabard::ReadingAnchor {
        source: "https://study.test/a".into(),
        revision: 42,
        text: 3,
        offset: 0,
        exact: "A passage".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: 600.0,
    };
    app.reading
        .anchors
        .insert(ReadTarget::primary(pane, a), anchor.clone());
    open(&mut app);
    assert_eq!(app.focused_read_target().unwrap().member, b);
    assert!(matches!(
        app.scope_controls().back,
        Some(HistoryTarget::Trail(_))
    ));
    assert!(app.tab_history_available(false));
    let effects = app.update(Action::Scope(ScopeCommand::Navigate(ScopeDirection::Back)));
    assert!(effects.contains(&Effect::RestoreReadingAnchor {
        target: ReadTarget::primary(pane, a),
        anchor
    }));
    assert_eq!(app.focused_read_target().unwrap().member, a);
    assert_eq!(
        app.scope_controls().forward,
        Some(HistoryTarget::Trail("Notes".into()))
    );
    app.update(Action::NavForward);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
    assert_eq!(app.reading.trails[&ReadTarget::primary(pane, b)], previous);
    app.update(Action::TabHistory(false));
    assert_eq!(app.focused_read_target().unwrap().member, x);
    assert_eq!(app.reading.trails[&peer], other);
    let layout = app.workbench_for_pane(pane).unwrap();
    assert_eq!(layout.slot_views().count(), 2);
    assert!(layout.has_tile(c));
    assert_eq!(app.scope_controls().forward, Some(HistoryTarget::Page));
    app.update(Action::NavForward);
    assert_eq!(app.focused_read_target().unwrap().member, b);
    assert!(app.reading.scope.crossing(false).is_some());
    app.update(Action::NavBack);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
}

#[test]
fn newer_page_precedes_the_layout_then_back_and_a_fork_do_not_reopen_it() {
    let Study {
        mut app,
        pane,
        members: [a, b, c, d, x],
        root: _root,
    } = study();
    open(&mut app);
    app.update(Action::ReadGraphMember(d));
    assert_eq!(app.scope_controls().back, Some(HistoryTarget::Page));
    app.update(Action::NavBack);
    assert_eq!(app.focused_read_target().unwrap().member, b);
    assert!(app.workbench_for_pane(pane).unwrap().has_tile(c));
    assert!(matches!(
        app.scope_controls().back,
        Some(HistoryTarget::Trail(_))
    ));
    app.update(Action::NavBack);
    assert_eq!(app.focused_read_target().unwrap().member, a);
    app.update(Action::ReadGraphMember(x));
    assert!(app.reading.scope.crossing(false).is_none());
    assert!(app.reading.scope.navigation.destination(true).is_none());
}

#[test]
fn repeated_equal_visits_and_personal_resume_keep_the_original_edge_without_a_catalog() {
    let Study {
        root,
        mut app,
        pane,
        members: [a, b, c, ..],
    } = study();
    open(&mut app);
    open(&mut app);
    app.reading.save(root.path()).unwrap();
    app.reading = ReadingState::load(root.path());
    assert_eq!(app.reading.load_error, None);
    assert_eq!(app.reading.scope.crossings.len(), 2);
    app.update(Action::NavBack);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
    app.update(Action::NavBack);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
    app.update(Action::NavForward);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
    assert!(app.reading.scope.crossing(true).is_some());
}

#[test]
fn a_different_open_replaces_only_the_active_forward_branch() {
    let Study {
        mut app,
        root: _root,
        ..
    } = study();
    open(&mut app);
    app.update(Action::NavBack);
    let stale = app.history_stops(Direction::Forward)[0].clone();
    app.update(Action::NamedArrangement(Command::Create("Other".into())));
    let effects = app.update(Action::NamedArrangement(Command::Apply));
    for effect in effects {
        if let Effect::SaveArrangement(write) = effect {
            app.write_arrangement(*write);
        }
    }
    app.update(Action::NamedArrangement(Command::Open("Other".into())));
    app.update(Action::NavBack);
    assert_eq!(
        app.scope_controls().forward,
        Some(HistoryTarget::Trail("Other".into()))
    );
    let forward = app.history_stops(Direction::Forward);
    assert_eq!(forward.len(), 1);
    assert_eq!(forward[0].title, "Other");
    app.update(Action::HistoryTo(stale));
    assert_eq!(app.history_stops(Direction::Forward), forward);
}

#[test]
fn failed_traversal_and_failed_open_leave_both_levels_and_cursor_untouched() {
    let Study {
        mut app,
        pane,
        members: [_, b, c, ..],
        root: _root,
    } = study();
    open(&mut app);
    let before = app.reading.scope.navigation.clone();
    let frame = app.frisket.clone();
    let edge = app.reading.scope.crossings.values_mut().next().unwrap();
    edge["before"]["panes"] = serde_json::Value::Null;
    for action in [
        Action::HistoryTo(app.history_stops(Direction::Back)[0].clone()),
        Action::NavBack,
        Action::NamedArrangement(Command::Open("Gone".into())),
    ] {
        let effects = app.update(action);
        assert!(!effects.contains(&Effect::SaveSession));
        assert_eq!(app.reading.scope.navigation, before);
        assert_eq!(app.frisket, frame);
        assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
    }
}

#[test]
fn opening_from_arrange_records_the_reader_not_the_selection_and_resume_keeps_focus() {
    let Study {
        mut app,
        pane,
        members: [a, b, c, _, x],
        root: _root,
    } = study();
    app.update(Action::Activity(
        crate::panes::kind::ARRANGE.into(),
        ActivityPlacement::Beside,
    ));
    let peer = app.active_pane;
    assert_ne!(peer, Some(pane));
    // Save the pair with the peer still focused.
    app.workbench_for_pane_mut(pane).unwrap().clear_tiles();
    app.workbench_for_pane_mut(pane)
        .unwrap()
        .open_split(&[b, c]);
    app.update(Action::NamedArrangement(Command::Create("Pair".into())));
    let effects = app.update(Action::NamedArrangement(Command::Apply));
    for effect in effects {
        if let Effect::SaveArrangement(write) = effect {
            app.write_arrangement(*write);
        }
    }
    app.workbench_for_pane_mut(pane).unwrap().clear_tiles();
    app.workbench_for_pane_mut(pane).unwrap().open_tile(a);
    app.update(Action::NamedArrangement(Command::Open("Pair".into())));
    assert_eq!(app.active_pane, peer);
    let nav = &app.reading.scope.navigation;
    assert_eq!(nav.destination(false).unwrap().place.focus, Some(a));
    assert_eq!(nav.current().unwrap().place.focus, Some(b));
    app.restore_scope_after_session();
    assert_eq!(app.active_pane, peer);
    assert!(app.tab_history_available(false));
    app.update(Action::TabHistory(false));
    assert_eq!(app.focused_read_target().unwrap().member, x);
    assert!(app.workbench_for_pane(pane).unwrap().has_tile(c));
}

#[test]
fn a_surface_that_attaches_after_open_steps_its_link_before_the_layout() {
    let Study {
        mut app,
        pane,
        members: [a, b, c, ..],
        root: _root,
    } = study();
    open(&mut app);
    app.content.note_live(
        b,
        Some(crate::content::ContentFacts {
            engine: inker::routing::ENGINE_GRAFT_SERVO.into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    );
    let target = ReadTarget::primary(pane, b);
    let commit = |url: &str| Action::ContentNavigationCommitted {
        member: b,
        url: url.into(),
    };
    app.update(commit("https://study.test/d"));
    assert_ne!(app.live_document(target), b);
    assert_eq!(app.scope_controls().back, Some(HistoryTarget::Page));
    let rows = app.history_stops(Direction::Back);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(matches!(rows[0].jump, history::menu::Jump::Surface {from, ..} if from == b));
    assert!(matches!(rows[1].jump, history::menu::Jump::Layout { .. }));
    app.update(Action::NavBack);
    assert_eq!(app.scope_controls().back, None);
    assert!(app.history_stops(Direction::Back).is_empty());
    app.update(Action::HistoryTo(rows[1].clone()));
    app.update(Action::NavBack);
    assert!(app.workbench_for_pane(pane).unwrap().has_tile(c));
    app.update(commit("https://study.test/b"));
    assert_eq!(app.live_document(target), b);
    assert!(matches!(
        app.scope_controls().back,
        Some(HistoryTarget::Trail(_))
    ));
    app.update(Action::NavBack);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
}

#[test]
fn back_menu_interleaves_the_layout_with_one_tabs_pages() {
    use history::menu::Jump;
    let Study {
        mut app,
        pane,
        members: [a, b, c, d, x],
        root: _root,
    } = study();
    open(&mut app);
    let peer = ReadTarget::primary(pane, c);
    let other = app.reading.trails[&peer].clone();
    let rows = app.history_stops(Direction::Back);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].text().starts_with('«') && rows[0].name().contains("layout"));
    assert!(rows[1].text().starts_with('‹'));
    assert!(matches!(rows[1].jump, Jump::Reader {to,..} if to==x));
    app.update(Action::ReadGraphMember(d));
    let newer = app.history_stops(Direction::Back);
    assert_eq!(newer.len(), 3, "{newer:?}");
    assert!(matches!(newer[0].jump, Jump::Reader {to,..} if to==b));
    assert!(matches!(newer[1].jump, Jump::Layout { distance: 2, .. }));
    app.update(Action::HistoryTo(rows[1].clone()));
    assert_eq!(
        app.focused_read_target().unwrap().member,
        d,
        "stale selection"
    );
    app.update(Action::HistoryTo(newer[2].clone()));
    assert_eq!(app.focused_read_target().unwrap().member, x);
    assert_eq!(app.reading.trails[&peer], other);
    assert!(app.workbench_for_pane(pane).unwrap().has_tile(c));
    for dest in [b, d] {
        app.update(Action::NavForward);
        assert_eq!(app.focused_read_target().unwrap().member, dest);
    }
    let layout = app
        .history_stops(Direction::Back)
        .into_iter()
        .find(|s| matches!(s.jump, Jump::Layout { .. }))
        .unwrap();
    app.update(Action::HistoryTo(layout));
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
    app.update(Action::NavForward);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
}

#[test]
fn back_menu_repeated_layouts_choose_an_exact_crossing() {
    use history::menu::Jump;
    let Study {
        mut app,
        pane,
        members: [a, b, c, ..],
        root: _root,
    } = study();
    for _ in 0..3 {
        open(&mut app);
    }
    let layouts: Vec<_> = app
        .history_stops(Direction::Back)
        .into_iter()
        .filter(|s| matches!(s.jump, Jump::Layout { .. }))
        .collect();
    assert_eq!(layouts.len(), 3);
    assert_eq!(layouts[0].text(), layouts[1].text());
    assert_ne!(layouts[0].jump, layouts[1].jump);
    app.update(Action::HistoryTo(layouts[2].clone()));
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
    for _ in 0..3 {
        app.update(Action::NavForward);
        assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
    }
    assert!(app.reading.scope.crossing(true).is_none());
}

#[test]
fn forward_menu_jumps_to_the_selected_layout_after_resume_without_a_catalog() {
    use history::menu::Jump;
    let Study {
        mut app,
        root,
        pane,
        members: [a, b, c, ..],
    } = study();
    for _ in 0..3 {
        open(&mut app);
    }
    for _ in 0..3 {
        app.update(Action::NavBack);
    }
    app.reading.save(root.path()).unwrap();
    app.reading = ReadingState::load(root.path());
    assert_eq!(app.reading.load_error, None);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
    let stops = app.history_stops(Direction::Forward);
    assert_eq!(stops.len(), 3, "{stops:?}");
    assert!(
        stops
            .iter()
            .all(|s| s.text() == "»  Notes" && s.name().contains("layout"))
    );
    assert_ne!(stops[0], stops[1]);
    assert!(matches!(stops[1].jump, Jump::Layout { distance: 2, .. }));
    app.update(Action::HistoryTo(stops[1].clone()));
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
    assert_eq!(app.history_stops(Direction::Forward).len(), 1);
    app.update(Action::NavBack);
    app.update(Action::NavBack);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
}

#[test]
fn forward_menu_keeps_local_pages_beside_the_layout_and_preserves_the_peer() {
    use history::menu::Jump;
    let Study {
        mut app,
        root: _root,
        pane,
        members: [a, b, c, d, x],
    } = study();
    open(&mut app);
    let peer = ReadTarget::primary(pane, c);
    let other = app.reading.trails[&peer].clone();
    app.update(Action::ReadGraphMember(d));
    app.update(Action::NavBack);
    app.update(Action::TabHistory(false));
    assert_eq!(app.focused_read_target().unwrap().member, x);
    let pages = app.history_stops(Direction::Forward);
    assert_eq!(pages.len(), 2, "{pages:?}");
    assert!(pages[0].text().starts_with('›') && pages[0].name().contains("Next page"));
    assert!(matches!(pages[0].jump,Jump::Reader{to,..} if to==b));
    assert!(matches!(pages[1].jump,Jump::Reader{to,..} if to==d));
    app.update(Action::HistoryTo(pages[1].clone()));
    assert_eq!(app.focused_read_target().unwrap().member, d);
    assert_eq!(app.reading.trails[&peer], other);
    assert!(app.workbench_for_pane(pane).unwrap().has_tile(c));
    app.update(Action::NavBack);
    assert_eq!(app.focused_read_target().unwrap().member, b);
    app.update(Action::NavBack);
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [a]);
}

#[test]
fn forward_menu_orders_the_immediate_layout_before_other_forward_pages() {
    use history::menu::Jump;
    let Study {
        mut app,
        root: _root,
        pane,
        members: [a, b, c, d, ..],
    } = study();
    let graph = app.graph_for_pane(pane).unwrap();
    let trail = app
        .reading
        .trails
        .entry(ReadTarget::primary(pane, a))
        .or_default();
    for member in [a, d] {
        trail.visit(ReadVisit {
            graph,
            member,
            view: None,
        });
    }
    trail.step(false);
    open(&mut app);
    app.update(Action::NavBack);
    let rows = app.history_stops(Direction::Forward);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(matches!(rows[0].jump, Jump::Layout { .. }));
    assert!(matches!(rows[1].jump,Jump::Reader{to,..} if to==d));
    app.update(Action::HistoryTo(rows[0].clone()));
    assert_eq!(app.workbench_for_pane(pane).unwrap().open_members(), [b, c]);
}
