// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::ask::{AskAnchor, AskKind};

fn window_asks(chrome: &ChromeSurfaces, class: &str) -> usize {
    let dom = chrome.dom.borrow();
    dom.all_with_class(dom.document(), class).len()
}

#[test]
fn a_window_ask_paints_in_its_own_window_only() {
    let mut app = App::test_stub();
    app.open_ask(AskAnchor::Window(1), AskKind::RenameSession(app.session_id));
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 600.0), (1, 640.0, 480.0)]);
    assert_eq!(window_asks(&chrome, "window-ask"), 1);
    assert!(chrome.runner.state().window_asks.contains_key(&1));
    assert!(!chrome.runner.state().window_asks.contains_key(&0));
}

#[test]
fn a_window_ask_shows_its_count_and_blocks_no_tile() {
    let mut app = App::test_stub();
    app.open_ask(AskAnchor::Window(0), AskKind::RenameSession(app.session_id));
    app.open_ask(AskAnchor::Window(0), AskKind::RenameSession(app.session_id));
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 600.0)]);
    assert_eq!(window_asks(&chrome, "window-ask"), 1);
    assert_eq!(window_asks(&chrome, "ask-count"), 1);
    let band = chrome.runner.state().window_asks[&0].clone();
    assert_eq!(band.count.as_deref(), Some("1 of 2"));
    assert!(!app.asks.blocks_page_input(uuid::Uuid::new_v4()));
}

#[test]
fn a_click_on_a_window_ask_gives_it_the_keys() {
    let mut app = App::test_stub();
    app.open_ask(AskAnchor::Window(0), AskKind::RenameSession(app.session_id));
    app.asks.blur();
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 600.0)]);
    let _ = chrome.scene(0, 1024, 600);
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    let rect = {
        let dom = chrome.dom.borrow();
        let band = dom.all_with_class(dom.document(), "window-ask")[0];
        chrome.layouts[0].node_rect(&dom, root, band).expect("laid out")
    };
    assert!(rect.1 > 0.0 && rect.3 > 0.0, "it sits under the bar: {rect:?}");
    let intents = chrome.click(0, rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0, 1024, 600);
    assert!(
        intents.contains(&ChromeIntent::Ask(AskAnchor::Window(0))),
        "{intents:?}"
    );
}

#[test]
fn an_input_for_a_page_with_no_tile_paints_as_a_window_ask() {
    let mut app = App::test_stub();
    let node = uuid::Uuid::new_v4();
    let anchor = app.member_ask_anchor(node);
    assert_eq!(anchor, AskAnchor::Window(0));
    app.open_ask(
        anchor,
        AskKind::SmolwebInput(crate::ui::SmolwebInputPrompt {
            node,
            requested_url: "gemini://capsule.test/search".into(),
            input_url: "gemini://capsule.test/search".into(),
            prompt: "Search for".into(),
            sensitive: false,
        }),
    );
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 600.0)]);
    assert_eq!(window_asks(&chrome, "window-ask"), 1);
    assert_eq!(window_asks(&chrome, "ask-line"), 1, "it takes a typed line");
    assert_eq!(chrome.runner.state().window_asks[&0].name, "input");
}
