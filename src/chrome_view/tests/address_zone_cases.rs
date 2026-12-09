// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The bar's centre zone (Unified UI 1): a capped pill between two strips
//! that drag the window.

use super::*;
use crate::chrome_layout::{ADDRESS_DRAG_STRIP_MIN_COMPACT, ADDRESS_PILL_MAX_WIDTH, ChromeLayout};
use cambium_rootstock::AppRegion;

type Rect = (f32, f32, f32, f32);

fn centre(rect: Rect) -> (f32, f32) {
    (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0)
}

/// The left strip, the pill and the right strip at one window size.
fn zone(chrome: &ChromeSurfaces, w: u32, h: u32) -> (Rect, Rect, Rect) {
    let dom = chrome.dom.borrow();
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    let sheet = crate::ui::chrome_sheet(&chrome.appearance);
    let zones = dom.all_with_class(root, "address-zone");
    assert_eq!(zones.len(), 1, "one centre zone");
    let strips = dom.all_with_class(zones[0], "address-drag-strip");
    assert_eq!(strips.len(), 2, "a strip on each side of the pill");
    let pills = dom.all_with_class(zones[0], "cambium-scope-location");
    assert_eq!(pills.len(), 1, "one pill");
    let rect = |node| crate::ui::subtree_node_rect(&dom, root, node, &sheet, w, h).unwrap();
    (rect(strips[0]), rect(pills[0]), rect(strips[1]))
}

fn zoom_one_app() -> App {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/first".into()));
    let mut config = app.shell_chrome_config().clone();
    config.appearance.ui_zoom = 1.0;
    app.set_shell_chrome_config(config);
    app
}

#[test]
fn address_pill_is_capped_and_centred_between_strips_that_drag_the_window() {
    let app = zoom_one_app();
    for (w, h) in [(720, 600), (1024, 600), (1440, 900), (2400, 900)] {
        let mut chrome = ChromeSurfaces::new();
        chrome.sync(&app, &[(0, w as f32, h as f32)]);
        let _ = chrome.scene(0, w, h);
        let (left, pill, right) = zone(&chrome, w, h);
        assert!(
            pill.2 <= ADDRESS_PILL_MAX_WIDTH + 0.5,
            "{w}: the pill is {} wide, over its cap",
            pill.2
        );
        assert!(
            left.0 + left.2 <= pill.0 + 0.5 && pill.0 + pill.2 <= right.0 + 0.5,
            "{w}: the strips sit either side of the pill"
        );
        assert!(
            (left.2 - right.2).abs() <= 1.0,
            "{w}: strips of {} and {} leave the pill off centre",
            left.2,
            right.2
        );
        for strip in [left, right] {
            assert!(
                strip.2 + 0.5 >= ADDRESS_DRAG_STRIP_MIN_COMPACT,
                "{w}: a strip {} wide is too thin to grab",
                strip.2
            );
            let (x, y) = centre(strip);
            assert_eq!(
                chrome.app_region_at(0, x, y, w, h),
                AppRegion::Drag,
                "{w}: a strip drags the window"
            );
            assert!(
                chrome.click(0, x, y, w, h).is_empty(),
                "{w}: a strip takes no click"
            );
        }
        let (x, y) = centre(pill);
        assert_eq!(
            chrome.app_region_at(0, x, y, w, h),
            AppRegion::NoDrag,
            "{w}: the pill is a control, not a handle"
        );
        if w == 2400 {
            assert!(
                pill.2 + 1.0 >= ADDRESS_PILL_MAX_WIDTH,
                "with room to spare the pill reaches its cap, not {}",
                pill.2
            );
        }
    }
}

#[test]
fn strips_beside_a_bottom_toolbar_do_not_drag_the_window() {
    let mut app = zoom_one_app();
    let layout = ChromeLayout {
        toolbar_bottom: true,
        ..app.shell_chrome_config().layout
    };
    app.update(Action::SetChromeLayout(layout));
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 600.0)]);
    let _ = chrome.scene(0, 1024, 600);
    let (left, _, right) = zone(&chrome, 1024, 600);
    for strip in [left, right] {
        let (x, y) = centre(strip);
        assert_eq!(chrome.app_region_at(0, x, y, 1024, 600), AppRegion::NoDrag);
        assert!(chrome.click(0, x, y, 1024, 600).is_empty());
    }
}
