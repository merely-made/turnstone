// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer's dock rule as the window frame lays it out (D34).

use super::*;
use crate::action::Action;
use crate::panes::{DrawerSettings, PaneKindId, kind};
use cambium::{Key, KeyEvent, NamedKey};

fn summon_four(app: &mut crate::app::App) {
    for kind in [
        kind::INSPECTOR,
        kind::TRAIL,
        kind::ARRANGE,
        kind::RESOURCE_NEIGHBORHOOD,
    ] {
        app.update(Action::SummonPane(PaneKindId::new(kind)));
    }
}

fn saved(app: &crate::app::App) -> TileTree {
    app.frisket
        .outer_workspace()
        .unwrap()
        .workspace
        .tiled()
        .clone()
}

fn prepare(frame: &mut OuterFrame, app: &crate::app::App, width: u32) {
    frame
        .prepare(
            &app.frisket,
            app.active_pane,
            None,
            (width, 700),
            &app.shell_chrome_config().appearance,
            app.session_id.as_uuid().as_u128(),
        )
        .expect("frame prepared");
}

/// The widths of the root split's two branches as laid out.
fn branch_widths(frame: &OuterFrame) -> (f32, f32) {
    let dom = frame.controls.dom.borrow();
    let layout = frame.layout.borrow();
    let mut branches: Vec<_> = dom
        .all_with_class(dom.document(), "frisket-branch")
        .into_iter()
        .filter_map(|node| layout.painted_rect(&dom, node))
        .collect();
    branches.sort_by(|a, b| a.0.total_cmp(&b.0));
    let stage = branches.first().expect("a Stage branch");
    let drawer = branches.last().expect("a drawer branch");
    (stage.2, drawer.2)
}

fn has_dialog(frame: &OuterFrame) -> bool {
    let dom = frame.controls.dom.borrow();
    nodes_at(&dom, frame.controls.root())
        .into_iter()
        .any(|node| attr(&dom, node, "role").as_deref() == Some("dialog"))
}

#[test]
fn a_docked_drawer_is_its_set_width_and_the_stage_keeps_its_floor() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let tree = saved(&app);
    for width in [1024, 1440, 2560] {
        let mut frame = OuterFrame::default();
        prepare(&mut frame, &app, width);
        let (stage, drawer) = branch_widths(&frame);
        assert!((drawer - 320.0).abs() < 1.0, "{width}: drawer {drawer}");
        assert!(stage >= 580.0, "{width}: stage {stage}");
        assert!(!frame.drawer_overlay_open());
    }
    assert_eq!(saved(&app), tree, "the saved tree is not rewritten");
}

#[test]
fn the_four_drawer_tools_stack_as_tabs_in_one_drawer() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let frame = app.frisket.outer_workspace().unwrap();
    let TileTree::Split { children, .. } = frame.workspace.tiled() else {
        panic!("expected the Stage and one drawer");
    };
    assert_eq!(children.len(), 2);
    let TileTree::Stack(drawer) = &children[1].tree else {
        panic!("the drawer is one stack");
    };
    assert_eq!(drawer.tabs.len(), 4);
}

#[test]
fn the_drawer_edge_is_not_draggable_while_docked() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let mut frame = OuterFrame::default();
    prepare(&mut frame, &app, 1440);
    assert!(
        !frame
            .controls
            .order()
            .iter()
            .any(|control| matches!(control, Control::Divider { .. })),
        "no divider of the drawer takes focus or a drag"
    );
}

#[test]
fn below_the_dock_point_the_drawer_is_an_overlay_and_the_saved_tree_stays() {
    let mut app = crate::app::App::test_stub();
    let mut frame = OuterFrame::default();
    summon_four(&mut app);
    let tree = saved(&app);
    prepare(&mut frame, &app, 899);
    assert!(frame.drawer_overlay_open(), "summoning opens the overlay");
    assert!(has_dialog(&frame));
    let (stage, _) = branch_widths(&frame);
    assert!(stage > 800.0, "the Stage keeps the window: {stage}");
    assert_eq!(saved(&app), tree);
    prepare(&mut frame, &app, 900);
    assert!(!frame.drawer_overlay_open(), "at the dock point it docks");
    assert!(!has_dialog(&frame));
    assert_eq!(saved(&app), tree);
}

#[test]
fn escape_and_an_outside_press_dismiss_the_overlay_without_touching_the_tree() {
    let mut app = crate::app::App::test_stub();
    let mut frame = OuterFrame::default();
    summon_four(&mut app);
    let tree = saved(&app);
    prepare(&mut frame, &app, 800);
    assert!(frame.drawer_overlay_open());

    let tab = Control::Tab(TileId(app.active_pane.unwrap().0));
    assert!(frame.focus_control(Some(tab)));
    frame.key(KeyEvent::new(Key::Named(NamedKey::Escape)));
    prepare(&mut frame, &app, 800);
    assert!(!frame.drawer_overlay_open() && !has_dialog(&frame));
    assert_eq!(saved(&app), tree);

    app.update(Action::SummonPane(PaneKindId::new(kind::TRAIL)));
    let tree = saved(&app);
    prepare(&mut frame, &app, 800);
    assert!(frame.drawer_overlay_open(), "summoning again reopens it");
    assert!(!frame.dismiss_overlay_outside(790.0, 300.0), "inside it");
    assert!(frame.dismiss_overlay_outside(100.0, 300.0));
    prepare(&mut frame, &app, 800);
    assert!(!frame.drawer_overlay_open() && !has_dialog(&frame));
    assert_eq!(saved(&app), tree);
}

#[test]
fn the_close_button_dismisses_the_overlay() {
    let mut app = crate::app::App::test_stub();
    let mut frame = OuterFrame::default();
    summon_four(&mut app);
    prepare(&mut frame, &app, 800);
    assert!(frame.controls.node(&Control::DrawerClose).is_some());
    frame.controls.click(&Control::DrawerClose);
    prepare(&mut frame, &app, 800);
    assert!(!frame.drawer_overlay_open());
}

#[test]
fn a_wider_drawer_width_moves_the_dock_point() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let mut frame = OuterFrame::default();
    prepare(&mut frame, &app, 950);
    assert!(!frame.controls.overlay_open(), "320 wide docks at 950");
    let mut wide = OuterFrame::default();
    wide.set_drawer_settings(DrawerSettings::from_stored(Some(400), None));
    prepare(&mut wide, &app, 950);
    let (_, drawer) = branch_widths(&wide);
    assert!(drawer < 1.0, "400 wide is an overlay at 950: {drawer}");
    prepare(&mut wide, &app, 980);
    let (_, drawer) = branch_widths(&wide);
    assert!((drawer - 400.0).abs() < 1.0, "and docks at 980: {drawer}");
}
