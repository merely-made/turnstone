use super::*;

#[test]
fn summoning_a_tool_reveals_it_from_a_maximized_reader_without_growing_on_reentry() {
    let mut app = App::test_stub();
    let graph = app.default_graph_pane();
    app.maximized = Some(graph);
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    let inspector = app.active_pane.unwrap();
    assert_ne!(inspector, graph);
    assert_eq!(app.maximized, Some(inspector));
    let count = app.frisket.iter_leaves().count();
    app.reveal_pane(graph);
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    assert_eq!(app.active_pane, Some(inspector));
    assert_eq!(app.maximized, Some(inspector));
    assert_eq!(app.frisket.iter_leaves().count(), count);
}

#[test]
fn floating_pane_moves_through_live_primary_and_lens_projections() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::ROSTER)));
    let roster = app.active_pane.expect("summoned roster is active");

    app.update(Action::FloatActivePane);
    assert!(app.frisket.outer_workspace().ok().is_some_and(|frame| {
        frame
            .workspace
            .floating()
            .iter()
            .any(|f| f.tile.id.0 == roster.0)
    }));

    app.update(Action::DockActivePane);
    assert!(app.frisket.outer_workspace().is_ok_and(|frame| {
        frame.workspace.floating().is_empty()
            && frame
                .workspace
                .tiled()
                .find(workbench::TileId(roster.0))
                .is_some()
    }));

    app.update(Action::FloatActivePane);
    app.update(Action::TearOutActivePane);
    assert_eq!(app.space_of(roster), Some(SpaceRef::Lens(0)));
    assert!(
        app.space(SpaceRef::Lens(0))
            .and_then(|s| s.outer_workspace().ok())
            .is_some_and(|frame| frame
                .workspace
                .floating()
                .iter()
                .any(|f| f.tile.id.0 == roster.0))
    );

    app.update(Action::ReturnActivePaneToPrimary);
    assert_eq!(app.space_of(roster), Some(SpaceRef::Primary));
    assert!(app.frisket.outer_workspace().ok().is_some_and(|frame| {
        frame
            .workspace
            .floating()
            .iter()
            .any(|f| f.tile.id.0 == roster.0)
    }));
    let events: Vec<_> = app
        .take_events()
        .into_iter()
        .map(|event| event.describe())
        .collect();
    assert!(events.iter().any(|event| event == "pane-floated roster"));
    assert!(events.iter().any(|event| event == "pane-docked roster"));
    assert!(events.iter().any(|event| event == "pane-torn-out roster"));
    assert!(events.iter().any(|event| event == "pane-returned roster"));
}

#[test]
fn summoning_multiple_utility_tools_tabs_them_in_one_right_drawer() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    let inspector = app.active_pane.unwrap();
    app.update(Action::SummonPane(PaneKindId::new(kind::TRAIL)));
    let trail = app.active_pane.unwrap();
    app.update(Action::SummonPane(PaneKindId::new(kind::ARRANGE)));
    let arrange = app.active_pane.unwrap();

    let frame = app.frisket.outer_workspace().unwrap();
    assert_eq!(
        frame.active_ids().len(),
        2,
        "Stage + single right-hand Utility Drawer, never 4 split strips"
    );
    assert!(frame.active_ids().contains(&workbench::TileId(arrange.0)));
    let workbench::TileTree::Split { children, .. } = frame.workspace.tiled() else {
        panic!("expected Stage + Utility Drawer split");
    };
    assert_eq!(children.len(), 2);
    let workbench::TileTree::Stack(drawer) = &children[1].tree else {
        panic!("right side should be a single tabbed Utility Drawer stack");
    };
    let tab_ids: Vec<_> = drawer.tabs.iter().map(|t| t.id.0).collect();
    assert_eq!(tab_ids, vec![inspector.0, trail.0, arrange.0]);
    assert_eq!(drawer.active, 2);
}

#[test]
fn show_downloads_reuses_an_overview_that_composes_downloads_and_marks_the_reveal() {
    let mut app = App::test_stub();
    app.update(Action::ShowDownloads);
    let overview = app.active_pane.expect("Ctrl+J opens Overview");
    assert!(matches!(app.pane_content(overview), Some(PaneContent::Gloss(_))));
    assert_eq!(app.section_reveal(overview), Some("downloads"));
    app.clear_section_reveal();
    let count = app.frisket.iter_leaves().count();
    app.reveal_pane(app.default_graph_pane());
    app.update(Action::ShowDownloads);
    assert_eq!(app.active_pane, Some(overview), "the open Overview is reused");
    assert_eq!(app.frisket.iter_leaves().count(), count);
    assert_eq!(app.section_reveal(overview), Some("downloads"));
}

#[test]
fn places_opens_next_to_the_focused_tool_without_displacing_the_drawer() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    let drawer = app.active_pane.unwrap();
    let toggle = Action::ToggleToolPane(PaneKindId::new(kind::COMMS));
    app.update(toggle.clone());
    let places = app.active_pane.unwrap();
    for attempt in 0..2 {
        if attempt > 0 {
            app.update(toggle.clone());
            app.reveal_pane(drawer);
            app.update(toggle.clone());
        }
        assert_eq!(app.active_pane, Some(places));
        let frame = app.frisket.outer_workspace().unwrap();
        let active = frame.active_tiled_ids();
        assert_eq!(active.len(), 3);
        assert_eq!(active[1], workbench::TileId(places.0));
        assert_eq!(active[2], workbench::TileId(drawer.0));
    }
}
