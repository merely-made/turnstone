use super::*;
#[test]
fn projections_with_shared_documents_keep_choices_across_cold_load() {
    let dir = tempfile::tempdir().unwrap();
    let a = ReadTarget::primary(PaneId(7), Uuid::from_u128(1));
    let b = ReadTarget {
        pane: PaneId(8),
        ..a
    };
    let mut state = ReadingState::load(dir.path());
    let mut value = state.preferences(a);
    value.step_text(true);
    value.step_column(false);
    state.preferences.set(a, value);
    state.find.entry(a).or_default().open = true;
    state.save(dir.path()).unwrap();
    let cold = ReadingState::load(dir.path());
    assert_eq!(cold.preferences(a), value);
    assert_eq!(cold.preferences(b), Default::default());
    assert!(cold.find.is_empty());
    assert_ne!(a.appearance(0), b.appearance(0));
}
#[test]
fn anchored_trails_roundtrip_per_pane() {
    let root = tempfile::tempdir().unwrap();
    let target = ReadTarget::primary(PaneId(7), Uuid::from_u128(1));
    let mut state = ReadingState::default();
    let anchor = tabard::ReadingAnchor {
        source: "https://example.test/a".into(),
        revision: 42,
        text: 3,
        offset: 0,
        exact: "A retained passage".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: 600.0,
    };
    state.anchors.insert(target, anchor.clone());
    let visit = ReadVisit {
        graph: crate::panes::GraphId::from_uuid(Uuid::from_u128(2)),
        member: target.member,
        view: None,
    };
    let next = ReadTarget::primary(target.pane, Uuid::from_u128(3));
    let trail = state.trails.entry(next).or_default();
    trail.visit(visit);
    trail.anchor_current(anchor.clone());
    trail.visit(ReadVisit {
        member: Uuid::from_u128(3),
        ..visit
    });
    state.save(root.path()).unwrap();
    let mut cold = ReadingState::load(root.path());
    assert_eq!(cold.anchors.get(&target), Some(&anchor));
    assert!(!cold.trails.keys().any(|t| t.pane == PaneId(8)));
    let trail = cold.trails.get_mut(&next).unwrap();
    assert_eq!(trail.step(false), Some(visit));
    assert_eq!(trail.current_anchor(), Some(&anchor));
}

#[test]
fn reading_back_restores_the_visit_in_its_owner_and_refuses_a_stale_owner() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/a".into()));
    let a = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(a));
    let pane = app.workbench_owner_pane().unwrap();
    let graph = app.graph_for_pane(pane).unwrap();
    let anchor = tabard::ReadingAnchor {
        source: "https://example.test/a".into(),
        revision: 42,
        text: 3,
        offset: 0,
        exact: "A retained passage".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: 600.0,
    };
    app.reading
        .trails
        .get_mut(&ReadTarget::primary(pane, a))
        .unwrap()
        .anchor_current(anchor.clone());
    app.update(Action::OpenAddress("https://example.test/b".into()));
    let b = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(b));
    let effects = app.read_action(ReadAction::Command(
        ReadTarget::primary(pane, b),
        cambium::ReadCommand::Back,
    ));
    assert_eq!(
        app.reading.trails[&ReadTarget::primary(pane, a)].current(),
        Some(&ReadVisit {
            graph,
            member: a,
            view: None
        })
    );
    assert_eq!(
        app.reading.trails[&ReadTarget::primary(pane, a)].current_anchor(),
        Some(&anchor)
    );
    assert!(effects.contains(&Effect::RestoreReadingAnchor {
        target: ReadTarget::primary(pane, a),
        anchor
    }));
    assert_eq!(
        app.browser_command_target().map(|(member, _)| member),
        Some(a)
    );
    let mut trail = tabard::ReadingTrail::default();
    trail.visit(ReadVisit {
        graph: crate::panes::GraphId::nil(),
        member: b,
        view: None,
    });
    trail.visit(ReadVisit {
        graph,
        member: a,
        view: None,
    });
    app.reading
        .trails
        .insert(ReadTarget::primary(pane, a), trail.clone());
    app.read_action(ReadAction::Command(
        ReadTarget::primary(pane, a),
        cambium::ReadCommand::Back,
    ));
    assert_eq!(
        app.reading.trails[&ReadTarget::primary(pane, a)],
        trail,
        "a stale graph owner cannot move the cursor"
    );
}

#[test]
fn a_bare_list_of_choices_is_refused_by_name_and_never_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reading-projections.json");
    std::fs::write(&path, b"[]").unwrap();
    let state = ReadingState::load(dir.path());
    let error = state
        .load_error
        .clone()
        .expect("an old reading file is refused");
    assert!(error.contains(&path.display().to_string()), "{error}");
    assert!(error.contains("a bare list of choices"), "{error}");
    assert!(state.save(dir.path()).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"[]");
}

#[test]
fn invalid_preferences_are_preserved_for_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("reading-projections.json");
    std::fs::write(&path, b"not json").unwrap();
    let state = ReadingState::load(dir.path());
    assert!(state.save(dir.path()).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"not json");
}

fn open_reading() -> (App, ReadTarget) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/reading".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(member));
    let target = ReadTarget::primary(app.active_pane.unwrap(), member);
    (app, target)
}

fn anchor_at(y: f32) -> tabard::ReadingAnchor {
    tabard::ReadingAnchor {
        source: "https://example.test/reading".into(),
        revision: 1,
        text: 4,
        offset: 0,
        exact: "A retained passage".into(),
        prefix: String::new(),
        suffix: String::new(),
        line_offset: 0.0,
        fallback_y: y,
    }
}

#[test]
fn duplicate_view_has_its_own_target_and_closing_the_primary_preserves_it() {
    let (mut app, first) = open_reading();
    let count = app.graph_runtimes.graph().node_count();
    let effects = app.update(Action::DuplicateView);
    assert!(effects.contains(&Effect::SaveSession));
    assert!(effects.contains(&Effect::SaveReadingPreferences));
    let second = app.focused_read_target().unwrap();
    assert_eq!(first.member, second.member);
    assert_ne!(first.id(), second.id());
    assert_eq!(app.workbench_documents(first.pane), vec![first.member]);
    assert_ne!(first.appearance(0), second.appearance(0));
    for target in [first, second] {
        assert_eq!(
            app.read_target_for_appearance(first.pane, first.member, target.appearance(0)),
            Some(target)
        );
    }
    app.update(Action::WorkbenchSplitOut {
        dragged: second.id(),
        axis: crate::action::WbAxis::Row,
        after: true,
    });
    assert_eq!(app.active_workbench().unwrap().slot_count(), 2);
    app.update(Action::ReadGraphMember(first.member));
    assert_eq!(app.active_workbench().unwrap().tile_count(), 2);
    app.update(Action::WorkbenchActivate(first.id()));
    app.update(Action::CloseWorkbenchTile);
    assert_eq!(
        app.active_workbench().unwrap().open_members(),
        vec![second.id()]
    );
    app.update(Action::ReadGraphMember(first.member));
    assert_eq!(app.focused_read_target(), Some(second));
    assert_eq!(app.active_workbench().unwrap().tile_count(), 1);
    app.update(Action::ReopenClosedReading);
    assert_eq!(app.focused_read_target(), Some(first));
    assert_eq!(app.active_workbench().unwrap().tile_count(), 2);
    app.update(Action::WorkbenchActivate(second.id()));
    app.update(Action::CloseWorkbenchTile);
    assert_eq!(
        app.active_workbench().unwrap().open_members(),
        vec![first.id()]
    );
    app.update(Action::ReopenClosedReading);
    assert_eq!(app.focused_read_target(), Some(second));
    assert_eq!(app.graph_runtimes.graph().node_count(), count);
    assert_eq!(app.browser_command_target().unwrap().0, first.member);
}

#[test]
fn duplicate_view_positions_and_histories_survive_session_reload() {
    let (mut app, first) = open_reading();
    app.update(Action::DuplicateView);
    let second = app.focused_read_target().unwrap();
    for (target, y) in [(first, 64.), (second, 490.)] {
        app.reading.anchors.insert(target, anchor_at(y));
        app.reading
            .trails
            .get_mut(&target)
            .unwrap()
            .anchor_current(anchor_at(y));
    }
    app.update(Action::Reading(ReadAction::Command(
        second,
        cambium::ReadCommand::Larger,
    )));
    let root = tempfile::tempdir().unwrap();
    let limits = app.project.forme_limits();
    crate::session::save_workbench(root.path(), app.active_workbench().unwrap(), limits).unwrap();
    app.reading.save(root.path()).unwrap();
    let present = [first.member].into_iter().collect();
    let restored = crate::session::load_workbench(root.path(), &present, limits).unwrap();
    assert_eq!(restored.tile_count(), 2);
    assert_eq!(restored.document_for_view(second.id()), first.member);
    let cold = ReadingState::load(root.path());
    assert_eq!(cold.load_error, None);
    assert_eq!(cold.active[&first.pane], second);
    assert_ne!(cold.preferences(first), cold.preferences(second));
    for (target, y) in [(first, 64.), (second, 490.)] {
        assert_eq!(cold.anchors[&target], anchor_at(y));
        assert_eq!(cold.trails[&target].current_anchor(), Some(&anchor_at(y)));
        assert_eq!(cold.trails[&target].current().unwrap().view, target.view);
    }
}

#[test]
fn duplicate_view_preserves_an_old_pane_history_without_view_ids() {
    let root = tempfile::tempdir().unwrap();
    let member = Uuid::from_u128(20);
    let pane = PaneId(5);
    let graph = crate::panes::GraphId::from_uuid(Uuid::from_u128(10));
    let wire = serde_json::json!({
        "choices": [],
        "trails": [[pane, {"entries": [{"graph": graph, "member": member}], "cursor": 0}]]
    });
    std::fs::write(
        root.path().join("reading-projections.json"),
        wire.to_string(),
    )
    .unwrap();
    let state = ReadingState::load(root.path());
    assert_eq!(state.load_error, None);
    let first = ReadTarget::primary(pane, member);
    assert_eq!(state.active[&pane], first);
    assert_eq!(state.trails[&first].current().unwrap().member, member);
    state.save(root.path()).unwrap();
    assert_eq!(ReadingState::load(root.path()).trails, state.trails);
}

#[test]
fn workbench_limits_preserve_live_and_saved_layout_on_refusal() {
    let (mut app, first) = open_reading();
    let source = crate::application::STOCK.replace(
        "[workspaces.main.settings]",
        "[workspaces.main.settings]\n\"forme.members\" = \"1\"",
    );
    app.project = crate::application::Selection::host(&source)
        .unwrap()
        .prepare("start")
        .unwrap();
    let limits = app.project.forme_limits();
    assert_eq!(limits.members, 1);
    let effects = app.update(Action::DuplicateView);
    assert!(!effects.contains(&Effect::SaveSession));
    assert!(
        app.reading
            .workbench_notice
            .as_ref()
            .unwrap()
            .contains("limit")
    );
    assert_eq!(
        app.active_workbench().unwrap().open_members(),
        vec![first.id()]
    );
    let root = tempfile::tempdir().unwrap();
    let mut layout = app.active_workbench().unwrap().clone();
    layout.duplicate_view(first.id()).unwrap();
    crate::session::save_workbench(root.path(), &layout, Default::default()).unwrap();
    let present = [first.member].into_iter().collect();
    let read = |limits| crate::session::load_workbench(root.path(), &present, limits);
    assert!(read(limits).unwrap_err().contains("limit"));
    assert!(crate::session::save_workbench(root.path(), &layout, limits).is_err());
    assert_eq!(
        read(Default::default()).unwrap().open_members(),
        layout.open_members()
    );
}

#[test]
fn duplicate_view_rail_reveals_the_exact_showing_from_map() {
    let (mut app, first) = open_reading();
    app.update(Action::DuplicateView);
    let duplicate = app.focused_read_target().unwrap();
    app.update(Action::SetWorkspaceMap(true));
    assert_eq!(app.active_pane, Some(app.default_graph_pane()));
    app.update(Action::WorkbenchActivate(first.id()));
    assert_eq!(app.active_pane, Some(first.pane));
    assert_eq!(app.focused_read_target(), Some(first));
    app.update(Action::SetWorkspaceMap(true));
    assert_eq!(app.active_pane, Some(app.default_graph_pane()));
    app.update(Action::WorkbenchActivate(duplicate.id()));
    assert_eq!(app.focused_read_target(), Some(duplicate));
    assert_eq!(app.active_workbench().unwrap().tile_count(), 2);
}

#[test]
fn duplicate_view_copies_the_passage_and_both_directions_then_diverges() {
    use cambium::ReadCommand::{Back, Forward, Larger};
    let (mut app, first) = open_reading();
    let graph_pane = app.default_graph_pane();
    let mut open = |parent, url: &str| {
        let member = app
            .with_graph_pane(graph_pane, |canvas| {
                canvas.open_member_as_new_node(Some(parent), url)
            })
            .unwrap();
        app.update(Action::ReadGraphMember(member));
        ReadTarget::primary(first.pane, member)
    };
    let source = open(first.member, "https://example.test/b");
    let last = open(source.member, "https://example.test/c");
    app.read_action(ReadAction::Command(last, Back));
    assert_eq!(app.focused_read_target(), Some(source));
    app.read_action(ReadAction::Command(source, Larger));
    let passage = tabard::ReadingAnchor {
        source: "https://example.test/b".into(),
        ..anchor_at(135.)
    };
    app.reading.anchors.insert(source, passage.clone());
    app.update(Action::DuplicateView);
    let copy = app.focused_read_target().unwrap();
    assert_eq!(copy.member, source.member);
    assert_ne!(copy.id(), source.id());
    assert_eq!(
        app.active_workbench().unwrap().open_members(),
        [first.id(), source.id(), copy.id(), last.id()]
    );
    assert_eq!(
        app.reading.preferences(copy),
        app.reading.preferences(source)
    );
    assert_eq!(app.reading.anchors[&copy], passage);
    let trail = &app.reading.trails[&copy];
    assert!(trail.can_back() && trail.can_forward());
    assert_eq!(trail.current().unwrap().view, copy.view);
    assert_eq!(trail.current_anchor(), Some(&passage));
    let original = app.reading.trails[&source].clone();
    app.update(Action::ReadGraphMember(source.member));
    assert_eq!(app.focused_read_target(), Some(copy));
    app.read_action(ReadAction::Command(copy, Larger));
    app.read_action(ReadAction::Command(copy, Forward));
    assert_eq!(app.focused_read_target(), Some(last));
    let effects = app.read_action(ReadAction::Command(last, Back));
    assert_eq!(app.focused_read_target(), Some(copy));
    assert!(effects.contains(&Effect::RestoreReadingAnchor {
        target: copy,
        anchor: passage
    }));
    assert_eq!(app.reading.trails[&source], original);
    assert_ne!(
        app.reading.preferences(copy),
        app.reading.preferences(source)
    );
    app.update(Action::WorkbenchActivate(first.id()));
    app.update(Action::ReadGraphMember(source.member));
    assert_eq!(app.focused_read_target(), Some(source));
    assert_eq!(app.active_workbench().unwrap().tile_count(), 4);
}

#[test]
fn duplicate_view_tear_out_carries_position_without_retargeting_the_primary() {
    let (mut app, first) = open_reading();
    app.update(Action::DuplicateView);
    let second = app.focused_read_target().unwrap();
    app.reading.anchors.insert(first, anchor_at(30.));
    app.reading.anchors.insert(second, anchor_at(95.));
    let history = app.reading.trails[&second].clone();
    app.update(Action::TearOutTile {
        member: second.id(),
    });
    let detached = app.focused_read_target().unwrap();
    assert!(detached.detached);
    assert_eq!(detached.id(), second.id());
    assert_eq!(detached.member, first.member);
    assert_eq!(app.reading.trails[&detached], history);
    assert_eq!(app.reading.anchors[&detached], anchor_at(95.));
    assert_eq!(app.reading.anchors[&first], anchor_at(30.));
    assert_eq!(
        app.workbench_for_pane(first.pane).unwrap().open_members(),
        [first.id()]
    );
    let slot = app.pane_window_slot(detached.pane);
    assert!(slot > 0);
    assert_eq!(
        app.read_target_for_appearance(
            detached.pane,
            first.member,
            detached.appearance(slot as u64)
        ),
        Some(detached)
    );
}
