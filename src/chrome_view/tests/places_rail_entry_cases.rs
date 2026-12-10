// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Activity Rail carries Places beside Inspect and Arrange (D48).

use super::*;

#[test]
fn the_rail_carries_places_and_its_press_toggles_the_tool() {
    let mut app = App::test_stub();
    let mut config = app.shell_chrome_config().clone();
    config.layout.activity_rail = true;
    app.set_shell_chrome_config(config);
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    for beside in ["Inspect", "Arrange", "Places"] {
        let _ = toolbar_point(&chrome, beside, 1024, 700);
    }
    let (x, y) = toolbar_point(&chrome, "Places", 1024, 700);
    assert_eq!(
        chrome.click(0, x, y, 1024, 700),
        vec![ChromeIntent::Tool(crate::panes::kind::PLACES.to_string())]
    );
}

#[test]
fn the_rail_places_entry_follows_the_pane_being_open() {
    let mut app = App::test_stub();
    let mut config = app.shell_chrome_config().clone();
    config.layout.activity_rail = true;
    app.set_shell_chrome_config(config);
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    let pressed = |chrome: &ChromeSurfaces| {
        let dom = chrome.dom.borrow();
        let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
        dom.all_with_class(root, "shell-control")
            .into_iter()
            .map(|node| dom.outer_html(node))
            .find(|html| html.contains("aria-label=\"Places\""))
            .expect("the Places entry")
            .contains("aria-pressed=\"true\"")
    };
    assert!(!pressed(&chrome));
    app.update(Action::SummonPane(crate::panes::PaneKindId::new(
        crate::panes::kind::PLACES,
    )));
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    assert!(pressed(&chrome));
}
