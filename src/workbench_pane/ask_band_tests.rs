// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::Action;
use crate::ask::{AskAction, AskAnchor, AskKind};
use crate::ui::{GeminiTrustPrompt, SmolwebInputPrompt};

fn trust(node: Uuid) -> AskKind {
    AskKind::GeminiTrust(GeminiTrustPrompt {
        node,
        requested_url: "gemini://capsule.test/".into(),
        fetch_url: "gemini://capsule.test/".into(),
        target: "capsule.test".into(),
        pinned: "aa".into(),
        seen: "bb".into(),
    })
}

fn secret(node: Uuid) -> AskKind {
    AskKind::SmolwebInput(SmolwebInputPrompt {
        node,
        requested_url: "gemini://capsule.test/login".into(),
        input_url: "gemini://capsule.test/login".into(),
        prompt: "Password".into(),
        sensitive: true,
    })
}

fn app_with_tile() -> (App, Uuid, crate::panes::PaneId) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://ask".into()));
    app.update(Action::OpenInWorkbench);
    let member = app.graph_runtimes.focused_member().unwrap();
    let owner = app
        .frisket
        .iter_leaves()
        .find(|(_, c, _)| matches!(c, crate::panes::PaneContent::Workbench))
        .unwrap()
        .0;
    (app, member, owner)
}

#[test]
fn a_tile_ask_paints_a_band_between_the_toolbar_and_the_page() {
    let (mut app, member, owner) = app_with_tile();
    let mut pane = WorkbenchPane::new();
    pane.sync(&app, owner, 800.0, 600.0);
    let page_before = pane.tiling().cells[0].body();
    assert_eq!(pane.tiling().cells[0].ask_rect().h, 0.0);
    {
        let dom = pane.dom.borrow();
        assert!(dom.all_with_class(dom.document(), "ask-band").is_empty());
    }

    app.open_ask(AskAnchor::Tile(member), trust(member));
    pane.sync(&app, owner, 800.0, 600.0);
    pane.scene(800, 600, 1.0);
    let cell = pane.tiling().cells[0].clone();
    let (toolbar, band, page) = (cell.toolbar_rect(), cell.ask_rect(), cell.body());
    assert!(band.h > 0.0);
    assert_eq!(band.y, toolbar.y + toolbar.h);
    assert_eq!(page.y, band.y + band.h);
    assert_eq!(page.h, page_before.h - band.h);

    let dom = pane.dom.borrow();
    let bands = dom.all_with_class(dom.document(), "ask-band");
    assert_eq!(bands.len(), 1);
    let html = dom.outer_html(bands[0]);
    assert!(html.contains("Certificate changed for capsule.test"));
    assert!(html.contains("ask-focused"));
    let (_, y, _, h) = pane.layout.visible_rect(&dom, bands[0]).unwrap();
    assert!((y - band.y).abs() < 1.0 && (h - band.h).abs() < 1.0);
}

#[test]
fn a_hidden_line_never_reaches_the_band_and_a_second_ask_shows_a_count() {
    let (mut app, member, owner) = app_with_tile();
    app.open_ask(AskAnchor::Tile(member), secret(member));
    app.open_ask(AskAnchor::Tile(member), trust(member));
    app.update(Action::Ask(AskAction::Insert("hunter2".into())));
    let mut pane = WorkbenchPane::new();
    pane.sync(&app, owner, 800.0, 600.0);
    let dom = pane.dom.borrow();
    let bands = dom.all_with_class(dom.document(), "ask-band");
    let html = dom.outer_html(bands[0]);
    assert!(!html.contains("hunter2"));
    assert!(html.contains(&"\u{2022}".repeat(7)));
    assert!(html.contains("1 of 2"));
}

#[test]
fn clicking_the_band_gives_its_ask_the_keys() {
    let (mut app, member, owner) = app_with_tile();
    let anchor = AskAnchor::Tile(member);
    app.open_ask(anchor, trust(member));
    app.update(Action::OmnibarOpen { command: false });
    assert_eq!(app.asks.focused_anchor(), None);
    app.update(Action::OmnibarClose);

    let mut pane = WorkbenchPane::new();
    pane.sync(&app, owner, 800.0, 600.0);
    pane.scene(800, 600, 1.0);
    let band = pane.tiling().cells[0].ask_rect();
    pane.click(band.x + band.w / 2.0, band.y + band.h / 2.0, 800, 600);
    let actions = pane.take_read_actions();
    assert!(matches!(
        actions.as_slice(),
        [Action::Ask(AskAction::Focus(focused))] if *focused == anchor
    ));
    for action in actions {
        app.update(action);
    }
    assert_eq!(app.asks.focused_anchor(), Some(anchor));
}
