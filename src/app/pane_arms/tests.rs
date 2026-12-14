// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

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
    app.update(Action::SummonPane(PaneKindId::new(
        kind::RESOURCE_NEIGHBORHOOD,
    )));
    let neighborhood = app.active_pane.unwrap();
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
    assert_eq!(tab_ids, vec![inspector.0, neighborhood.0, arrange.0]);
    assert_eq!(drawer.active, 2);
}

#[test]
fn show_history_summons_an_overview_that_composes_history_and_reuses_it() {
    let mut app = App::test_stub();
    app.update(Action::ShowHistory);
    let overview = app.active_pane.expect("Ctrl+H opens Overview");
    match app.pane_content(overview) {
        Some(PaneContent::Gloss(cfg)) => assert_eq!(
            cfg.sections,
            vec!["recent", "this-node", "removed", "downloads"],
            "history ahead of the default Downloads"
        ),
        other => panic!("expected an Overview, got {other:?}"),
    }
    assert_eq!(app.section_reveal(overview), Some("recent"));
    app.clear_section_reveal();
    let count = app.frisket.iter_leaves().count();
    app.reveal_pane(app.default_graph_pane());
    app.update(Action::ShowHistory);
    assert_eq!(app.active_pane, Some(overview), "the open Overview is reused");
    assert_eq!(app.frisket.iter_leaves().count(), count);
    assert_eq!(app.section_reveal(overview), Some("recent"));
}

#[test]
fn show_history_adds_recent_to_an_open_overview_reveals_it_and_opens_no_second() {
    let mut app = App::test_stub();
    app.update(Action::ShowDownloads);
    let overview = app.active_pane.unwrap();
    app.clear_section_reveal();
    app.reveal_pane(app.default_graph_pane());
    app.update(Action::ShowHistory);
    assert_eq!(app.active_pane, Some(overview), "the open Overview is revealed");
    assert_eq!(overviews(&app), vec![overview], "no second Overview opens");
    match app.pane_content(overview) {
        Some(PaneContent::Gloss(cfg)) => assert_eq!(
            cfg.sections,
            vec!["recent", "downloads"],
            "only the one section asked for, at the front"
        ),
        other => panic!("expected an Overview, got {other:?}"),
    }
    assert_eq!(app.section_reveal(overview), Some("recent"));
}

#[test]
fn show_downloads_adds_downloads_to_an_open_overview_reveals_it_and_opens_no_second() {
    let mut app = App::test_stub();
    app.update(Action::ShowHistory);
    let overview = app.active_pane.unwrap();
    let cut = |app: &mut App| {
        let space = app.space_of(overview).unwrap();
        let cfg = app
            .space_mut(space)
            .and_then(|layout| layout.content_mut(overview))
            .and_then(|content| content.composition_mut())
            .unwrap();
        cfg.sections.retain(|id| id != "downloads");
    };
    cut(&mut app);
    app.clear_section_reveal();
    app.reveal_pane(app.default_graph_pane());
    app.update(Action::ShowDownloads);
    assert_eq!(app.active_pane, Some(overview));
    assert_eq!(overviews(&app), vec![overview]);
    match app.pane_content(overview) {
        Some(PaneContent::Gloss(cfg)) => assert_eq!(
            cfg.sections,
            vec!["downloads", "recent", "this-node", "removed"],
            "the rest of the person's composition is left alone"
        ),
        other => panic!("expected an Overview, got {other:?}"),
    }
    assert_eq!(app.section_reveal(overview), Some("downloads"));
}

/// Every Overview in the primary space, in layout order.
fn overviews(app: &App) -> Vec<PaneId> {
    app.frisket
        .iter_leaves()
        .filter(|(_, content, _)| matches!(content, PaneContent::Gloss(_)))
        .map(|(id, _, _)| id)
        .collect()
}

#[test]
fn every_way_to_summon_overview_reveals_the_same_pane() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::GLOSS)));
    let overview = app.active_pane.unwrap();
    for action in [
        Action::SummonPane(PaneKindId::new(kind::GLOSS)),
        Action::ShowHistory,
        Action::ShowDownloads,
        Action::SummonPane(PaneKindId::new(kind::GLOSS)),
    ] {
        app.reveal_pane(app.default_graph_pane());
        app.update(action);
        assert_eq!(app.active_pane, Some(overview));
        assert_eq!(overviews(&app), vec![overview]);
    }
    // The palette and the Panes menu offer the same summon action.
    assert!(app.available_actions().iter().any(|(label, action)| {
        label == "Open Overview" && *action == Action::SummonPane(PaneKindId::new(kind::GLOSS))
    }));
}

#[test]
fn two_saved_overviews_both_stay_and_the_commands_go_to_the_first() {
    let mut app = App::test_stub();
    app.update(Action::ShowDownloads);
    let first = app.active_pane.unwrap();
    let second = PaneId(app.next_pane_id);
    let anchor = crate::pane::path_of(app.space(SpaceRef::Primary).unwrap(), first).unwrap_or_default();
    let placed = app.space_mut(SpaceRef::Primary).unwrap().summon_leaf(
        &anchor,
        InsertSide::Right,
        PaneNode::Leaf {
            pane_id: second,
            content: PaneContent::Gloss(crate::panes::PaneComposition {
                sections: vec!["downloads".into()],
                in_drawer: false,
            }),
            graph_id: GraphId::nil(),
        },
    );
    assert!(placed);
    app.next_pane_id += 1;
    app.index_pane_spaces();
    assert_eq!(overviews(&app).len(), 2, "nothing deletes a saved pane");
    let layout_first = overviews(&app)[0];

    app.reveal_pane(app.default_graph_pane());
    app.update(Action::SummonPane(PaneKindId::new(kind::GLOSS)));
    assert_eq!(app.active_pane, Some(layout_first));
    app.reveal_pane(app.default_graph_pane());
    app.update(Action::ShowHistory);
    assert_eq!(app.active_pane, Some(layout_first));
    assert_eq!(overviews(&app).len(), 2);
}

#[test]
fn each_space_has_its_own_overview() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::ROSTER)));
    app.update(Action::TearOutActivePane);
    let lens = app.active_pane.unwrap();
    let lens_space = app.space_of(lens).unwrap();
    assert_ne!(lens_space, SpaceRef::Primary);

    app.update(Action::ShowDownloads);
    let in_lens = app.active_pane.unwrap();
    assert_eq!(app.space_of(in_lens), Some(lens_space));
    app.update(Action::ShowHistory);
    assert_eq!(app.active_pane, Some(in_lens), "the lens space reuses its own");

    app.reveal_pane(app.default_graph_pane());
    app.update(Action::ShowDownloads);
    let in_primary = app.active_pane.unwrap();
    assert_ne!(in_primary, in_lens, "the primary space has its own Overview");
    assert_eq!(app.space_of(in_primary), Some(SpaceRef::Primary));
    assert_eq!(overviews(&app), vec![in_primary]);
}

#[test]
fn the_palette_offers_show_history_and_no_trail_row() {
    let app = App::test_stub();
    let rows = app.available_actions();
    assert!(
        rows.iter()
            .any(|(label, action)| label == "Show history" && *action == Action::ShowHistory)
    );
    assert!(rows.iter().all(|(label, _)| !label.contains("Trail")));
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

/// The tabs of the Utility Drawer stack (the right-hand stack), by pane id.
fn drawer_tabs(app: &App) -> Vec<u64> {
    let frame = app.frisket.outer_workspace().unwrap();
    let workbench::TileTree::Split { children, .. } = frame.workspace.tiled() else {
        return Vec::new();
    };
    match &children[children.len() - 1].tree {
        workbench::TileTree::Stack(stack) => stack.tabs.iter().map(|tab| tab.id.0).collect(),
        _ => Vec::new(),
    }
}

fn overview_on_stage(app: &mut App, on_stage: bool) {
    let mut chrome = app.shell_chrome_config().clone();
    chrome.overview_on_stage = on_stage;
    app.set_shell_chrome_config(chrome);
}

#[test]
fn overview_opens_as_a_drawer_tab_by_default_and_a_second_summon_reveals_it() {
    let mut app = App::test_stub();
    assert!(!app.shell_chrome_config().overview_on_stage);
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    let inspector = app.active_pane.unwrap();
    app.update(Action::ShowHistory);
    let overview = app.active_pane.expect("Ctrl+H opens Overview");
    assert!(app.pane_content(overview).is_some_and(PaneContent::is_drawer_tool));
    assert_eq!(drawer_tabs(&app), vec![inspector.0, overview.0], "beside Inspect");
    let frame = app.frisket.outer_workspace().unwrap();
    assert_eq!(frame.active_ids().len(), 2, "Stage + one drawer, the Stage is not split");

    app.update(Action::ShowDownloads);
    assert_eq!(app.active_pane, Some(overview), "a second summon reveals the first");
    assert_eq!(drawer_tabs(&app), vec![inspector.0, overview.0]);
    assert_eq!(app.section_reveal(overview), Some("downloads"));
}

#[test]
fn the_first_drawer_tool_may_be_an_overview() {
    let mut app = App::test_stub();
    app.update(Action::ShowDownloads);
    let overview = app.active_pane.unwrap();
    assert_eq!(drawer_tabs(&app), vec![overview.0]);
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    let inspector = app.active_pane.unwrap();
    assert_eq!(drawer_tabs(&app), vec![overview.0, inspector.0]);
}

#[test]
fn with_the_stage_setting_overview_opens_on_the_stage_as_before() {
    let mut app = App::test_stub();
    overview_on_stage(&mut app, true);
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    app.update(Action::ShowHistory);
    let overview = app.active_pane.unwrap();
    assert!(!app.pane_content(overview).is_some_and(PaneContent::is_drawer_tool));
    let frame = app.frisket.outer_workspace().unwrap();
    assert_eq!(frame.active_ids().len(), 3, "the Stage splits for Overview");
    assert!(
        frame.panes.get(&overview.0).is_some_and(|(content, _)| !content.is_drawer_tool()),
        "and Inspect stays the only tool its stack holds as a drawer"
    );
}

#[test]
fn changing_the_setting_leaves_an_open_overview_where_it_is() {
    let mut app = App::test_stub();
    app.update(Action::ShowHistory);
    let in_drawer = app.active_pane.unwrap();
    overview_on_stage(&mut app, true);
    app.update(Action::ShowHistory);
    assert_eq!(app.active_pane, Some(in_drawer), "the open Overview is reused");
    assert!(app.pane_content(in_drawer).is_some_and(PaneContent::is_drawer_tool));

    let mut app = App::test_stub();
    overview_on_stage(&mut app, true);
    app.update(Action::ShowHistory);
    let on_stage = app.active_pane.unwrap();
    overview_on_stage(&mut app, false);
    app.update(Action::ShowHistory);
    assert_eq!(app.active_pane, Some(on_stage));
    assert!(!app.pane_content(on_stage).is_some_and(PaneContent::is_drawer_tool));
}

#[test]
fn a_layout_saved_before_the_drawer_held_overviews_loads_as_saved_on_the_stage() {
    let saved: PaneContent =
        serde_json::from_value(serde_json::json!({ "Gloss": { "sections": ["recent"] } })).unwrap();
    assert!(!saved.is_drawer_tool());
    let stage = serde_json::to_string(&saved).unwrap();
    assert!(!stage.contains("in_drawer"), "a Stage Overview saves as it always did");
    let kept: PaneContent = serde_json::from_str(
        &serde_json::to_string(&PaneContent::Gloss(crate::panes::PaneComposition {
            sections: vec!["recent".into()],
            in_drawer: true,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(kept.is_drawer_tool());
}
