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

/// The divider between the Stage and the docked drawer.
fn drawer_divider(frame: &OuterFrame) -> Control {
    frame
        .controls
        .order()
        .into_iter()
        .find(|control| matches!(control, Control::Divider { .. }))
        .expect("the drawer's divider takes focus while docked")
}

fn center(frame: &OuterFrame, control: &Control) -> (f32, f32) {
    let node = frame.controls.node(control).expect("a node");
    let dom = frame.controls.dom.borrow();
    let (x, y, w, h) = frame.layout.borrow().painted_rect(&dom, node).unwrap();
    (x + w / 2.0, y + h / 2.0)
}

#[test]
fn the_drawer_edge_is_a_divider_whose_drag_sets_the_width_while_docked() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let tree = saved(&app);
    let mut frame = OuterFrame::default();
    prepare(&mut frame, &app, 1440);
    let divider = drawer_divider(&frame);
    let Control::Divider { path, index, .. } = divider.clone() else {
        unreachable!()
    };
    assert_eq!(frame.drawer_divider_side(&path, index), Some(true));
    assert!(
        frame.controls.resize(&divider, 0.01).is_none(),
        "a drawer divider writes no shares"
    );
    let (x, y) = center(&frame, &divider);
    let Some(HeaderHit::Divider {
        area,
        shares,
        gaps,
        ..
    }) = frame.hit(x, y)
    else {
        panic!("the drawer's divider is hit");
    };
    let at = |pointer: f32| frame.drawer_width_at(pointer, area, &shares, &gaps, index, true);
    assert_eq!(at(x), 320);
    assert_eq!(at(x - 40.0), 360, "left of the start widens a right drawer");
    assert_eq!(at(x + 40.0), 280, "right of it narrows it");
    assert_eq!(at(x + 400.0), 200, "the range's least");
    assert_eq!(at(0.0), 860, "the Stage keeps its 580 floor of 1440");
    assert_eq!(saved(&app), tree);
}

#[test]
fn a_drag_in_progress_moves_the_drawer_and_letting_go_returns_to_the_setting() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let mut frame = OuterFrame::default();
    prepare(&mut frame, &app, 1440);
    frame.set_drawer_drag(Some(400.0));
    prepare(&mut frame, &app, 1440);
    let (_, drawer) = branch_widths(&frame);
    assert!((drawer - 400.0).abs() < 1.0, "{drawer}");
    frame.set_drawer_drag(None);
    prepare(&mut frame, &app, 1440);
    let (_, drawer) = branch_widths(&frame);
    assert!((drawer - 320.0).abs() < 1.0, "{drawer}");
}

#[test]
fn keys_and_accessibility_steps_on_the_drawer_divider_change_the_width_by_its_step() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let mut frame = OuterFrame::default();
    prepare(&mut frame, &app, 1440);
    let divider = drawer_divider(&frame);
    assert!(frame.focus_control(Some(divider.clone())));

    let (events, _) = frame.key(KeyEvent::new(Key::Named(NamedKey::ArrowLeft)));
    assert!(events.is_empty(), "no shares move");
    assert_eq!(frame.take_drawer_width_request(), Some(330), "left widens");
    let (events, _) = frame.key(KeyEvent::new(Key::Named(NamedKey::ArrowRight)));
    assert!(events.is_empty());
    assert_eq!(frame.take_drawer_width_request(), Some(310), "right narrows");
    frame.key(KeyEvent::new(Key::Named(NamedKey::Home)));
    assert_eq!(frame.take_drawer_width_request(), Some(860));
    assert_eq!(frame.take_drawer_width_request(), None, "taken once");

    let route = frame.controls.route(divider);
    let events = frame
        .accessibility_action(&route, accesskit::Action::Increment)
        .expect("the a11y value works");
    assert!(events.is_empty());
    assert_eq!(frame.take_drawer_width_request(), Some(310), "increment moves it right");
}

#[test]
fn a_folded_drawers_divider_stays_inert_and_overlay_is_unchanged() {
    let mut app = crate::app::App::test_stub();
    summon_four(&mut app);
    let mut frame = OuterFrame::default();
    prepare(&mut frame, &app, 800);
    assert!(
        !frame
            .controls
            .order()
            .iter()
            .any(|control| matches!(control, Control::Divider { .. })),
        "no divider takes focus or a drag in the overlay"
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

#[test]
fn a_click_on_the_overlays_close_button_hits_it_and_closes_the_overlay() {
    let mut app = crate::app::App::test_stub();
    let mut frame = OuterFrame::default();
    summon_four(&mut app);
    prepare(&mut frame, &app, 800);
    let (x, y) = center(&frame, &Control::DrawerClose);
    assert!(
        matches!(frame.hit(x, y), Some(HeaderHit::DrawerClose)),
        "a physical click lands on the close button"
    );
    // What the shell's press handler does with that hit.
    frame.controls.click(&Control::DrawerClose);
    prepare(&mut frame, &app, 800);
    assert!(!frame.drawer_overlay_open() && !has_dialog(&frame));
}
