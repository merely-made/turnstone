// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The compact and regular bars keep one Drawer button that reopens the overlay
//! drawer at its last tab (D54, D62).

use super::*;
use crate::outer_frame::OuterFrame;
use crate::panes::{PaneKindId, kind};

/// The bar loses the caption buttons' width where the platform draws them in
/// the title row (`caption_width`); macOS draws none there, so the same bar
/// density needs a narrower window.
const CAPTIONS: f32 = if cfg!(target_os = "macos") { 108.0 } else { 0.0 };
const COMPACT: (f32, f32) = (700.0 - CAPTIONS, 700.0);
const WIDE: (f32, f32) = (1400.0, 700.0);

fn bar_has(chrome: &ChromeSurfaces, name: &str) -> bool {
    let dom = chrome.dom.borrow();
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    dom.all_with_class(root, "shell-control")
        .into_iter()
        .any(|node| dom.outer_html(node).contains(&format!("aria-label=\"{name}\"")))
}

fn synced(app: &App, (w, h): (f32, f32)) -> ChromeSurfaces {
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(app, &[(0, w, h)]);
    chrome
}

fn press(chrome: &mut ChromeSurfaces, name: &str, (w, h): (f32, f32)) -> Vec<ChromeIntent> {
    let (x, y) = toolbar_point(chrome, name, w as u32, h as u32);
    chrome.click(0, x, y, w as u32, h as u32)
}

#[test]
fn the_compact_bar_has_the_drawer_button_and_the_wide_bar_does_not() {
    crate::panes::note_drawer_overlay(None);
    let app = App::test_stub();
    let compact = synced(&app, COMPACT);
    assert!(bar_has(&compact, "Open Drawer"));
    let wide = synced(&app, WIDE);
    assert!(!bar_has(&wide, "Open Drawer") && !bar_has(&wide, "Close Drawer"));
    assert!(bar_has(&wide, "Show history"), "the wide bar keeps its History button");
    assert!(!bar_has(&compact, "Show history"));
}

#[test]
fn the_buttons_name_follows_the_drawer_and_its_press_shows_or_hides_the_overlay() {
    crate::panes::note_drawer_overlay(None);
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    let mut hidden = synced(&app, COMPACT);
    assert!(bar_has(&hidden, "Open Drawer") && !bar_has(&hidden, "Close Drawer"));
    assert_eq!(press(&mut hidden, "Open Drawer", COMPACT), vec![ChromeIntent::DrawerOverlay(true)]);

    crate::panes::note_drawer_overlay(Some(true));
    let mut shown = synced(&app, COMPACT);
    assert!(bar_has(&shown, "Close Drawer") && !bar_has(&shown, "Open Drawer"));
    assert_eq!(press(&mut shown, "Close Drawer", COMPACT), vec![ChromeIntent::DrawerOverlay(false)]);
    crate::panes::note_drawer_overlay(None);
}

#[test]
fn with_no_drawer_tab_open_the_button_opens_inspect() {
    crate::panes::note_drawer_overlay(None);
    let app = App::test_stub();
    let mut chrome = synced(&app, COMPACT);
    assert_eq!(
        press(&mut chrome, "Open Drawer", COMPACT),
        vec![ChromeIntent::Tool(kind::INSPECTOR.to_string())]
    );
}

/// A bar between 540 and 700 logical px once the caption controls are taken
/// out: the Regular density (D62).
const REGULAR: (f32, f32) = (860.0 - CAPTIONS, 700.0);
const TINY: (f32, f32) = (400.0 - CAPTIONS, 700.0);

fn has_drawer_button(chrome: &ChromeSurfaces) -> bool {
    bar_has(chrome, "Open Drawer") || bar_has(chrome, "Close Drawer")
}

#[test]
fn the_regular_bar_has_the_drawer_button_before_panes_and_the_tiny_and_wide_bars_do_not() {
    crate::panes::note_drawer_overlay(None);
    let app = App::test_stub();
    assert!(bar_has(&synced(&app, REGULAR), "Open Drawer"));
    assert!(!bar_has(&synced(&app, REGULAR), "Show history"), "regular has no History button");
    assert!(!has_drawer_button(&synced(&app, TINY)), "the tiny bar is unchanged");
    assert!(!has_drawer_button(&synced(&app, WIDE)), "the wide bar is unchanged");
}

#[test]
fn on_the_regular_bar_the_button_follows_the_overlay_drawer() {
    crate::panes::note_drawer_overlay(None);
    let mut app = App::test_stub();
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    crate::panes::note_drawer_overlay(Some(false));
    let mut hidden = synced(&app, REGULAR);
    assert!(bar_has(&hidden, "Open Drawer") && !bar_has(&hidden, "Close Drawer"));
    assert_eq!(press(&mut hidden, "Open Drawer", REGULAR), vec![ChromeIntent::DrawerOverlay(true)]);

    crate::panes::note_drawer_overlay(Some(true));
    let mut shown = synced(&app, REGULAR);
    assert!(bar_has(&shown, "Close Drawer") && !bar_has(&shown, "Open Drawer"));
    assert_eq!(press(&mut shown, "Close Drawer", REGULAR), vec![ChromeIntent::DrawerOverlay(false)]);
    crate::panes::note_drawer_overlay(None);
}

#[test]
fn on_the_regular_bar_a_docked_drawer_has_no_button_and_no_drawer_tool_opens_inspect() {
    crate::panes::note_drawer_overlay(None);
    let mut app = App::test_stub();
    let mut chrome = synced(&app, REGULAR);
    assert_eq!(
        press(&mut chrome, "Open Drawer", REGULAR),
        vec![ChromeIntent::Tool(kind::INSPECTOR.to_string())],
        "with no drawer tool open the button opens Inspect"
    );
    // A drawer tool is open and the overlay is not named: the drawer is docked.
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    assert!(!has_drawer_button(&synced(&app, REGULAR)), "docked: nothing to do");
}

fn prepare(frame: &mut OuterFrame, app: &App, width: u32) {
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

fn drawer_active(app: &App) -> Option<u64> {
    let frame = app.frisket.outer_workspace().ok()?;
    let workbench::TileTree::Split { children, .. } = frame.workspace.tiled() else {
        return None;
    };
    match &children.last()?.tree {
        workbench::TileTree::Stack(stack) => stack.tabs.get(stack.active).map(|tab| tab.id.0),
        _ => None,
    }
}

#[test]
fn a_press_reopens_the_overlay_at_the_tab_it_last_showed_and_a_press_closes_it() {
    let mut app = App::test_stub();
    let mut frame = OuterFrame::default();
    for tool in [kind::INSPECTOR, kind::ARRANGE, kind::RESOURCE_NEIGHBORHOOD] {
        app.update(Action::SummonPane(PaneKindId::new(tool)));
    }
    // Arrange is the tab the drawer last showed.
    app.update(Action::SummonPane(PaneKindId::new(kind::ARRANGE)));
    let arrange = app.active_pane.unwrap();
    prepare(&mut frame, &app, 800);
    assert!(frame.drawer_overlay_open());
    assert_eq!(crate::panes::drawer_overlay_shown(), Some(true));
    let saved = app.frisket.outer_workspace().unwrap().workspace.tiled().clone();

    crate::panes::request_drawer_overlay(false);
    assert_eq!(crate::panes::drawer_overlay_shown(), Some(false), "the bar reads it at once");
    prepare(&mut frame, &app, 800);
    assert!(!frame.drawer_overlay_open(), "a press while it shows closes it");

    // Something else holds the focus while the drawer is hidden.
    app.reveal_pane(app.default_graph_pane());
    prepare(&mut frame, &app, 800);
    assert!(!frame.drawer_overlay_open());

    crate::panes::request_drawer_overlay(true);
    prepare(&mut frame, &app, 800);
    assert!(frame.drawer_overlay_open(), "a press while it is hidden reopens it");
    assert_eq!(drawer_active(&app), Some(arrange.0), "at the tab it last showed");
    assert_eq!(
        app.frisket.outer_workspace().unwrap().workspace.tiled().clone(),
        saved,
        "the saved tree is untouched"
    );
    crate::panes::note_drawer_overlay(None);
}

#[test]
fn a_docked_drawer_drops_the_request() {
    let mut app = App::test_stub();
    let mut frame = OuterFrame::default();
    app.update(Action::SummonPane(PaneKindId::new(kind::INSPECTOR)));
    crate::panes::request_drawer_overlay(true);
    prepare(&mut frame, &app, 1400);
    assert!(!frame.drawer_overlay_open());
    assert_eq!(crate::panes::take_drawer_overlay_request(), None, "the request ended there");
    assert_eq!(crate::panes::drawer_overlay_shown(), None, "docked has no overlay to name");
}
