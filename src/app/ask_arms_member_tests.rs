// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! An Ask whose page has no open tile shows as a window Ask (D52), and still
//! answers to its page.

use uuid::Uuid;

use super::super::App;
use crate::action::{Action, Effect, Update};
use crate::ask::{AskAction, AskAnchor};
use crate::content::NodeContent;

const URL: &str = "gemini://capsule.test/search";

/// A page fetch awaiting input, with its tile open or not.
fn input_asked(app: &mut App, tile: bool) -> Uuid {
    app.update(Action::OpenAddress(URL.into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    if tile {
        app.update(Action::ReadGraphMember(node));
    }
    app.content.note_requested(node);
    let request = app.content.active_fetch(node).unwrap();
    app.apply_update(Update::SmolwebInputRequested {
        request,
        node,
        url: URL.into(),
        input_url: URL.into(),
        prompt: "Search terms".into(),
        sensitive: false,
    });
    node
}

fn trust_asked(app: &mut App, tile: bool) -> Uuid {
    app.update(Action::OpenAddress(URL.into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    if tile {
        app.update(Action::ReadGraphMember(node));
    }
    app.content.note_requested(node);
    let request = app.content.active_fetch(node).unwrap();
    app.apply_update(Update::GeminiCertificateChanged {
        request,
        node,
        url: URL.into(),
        fetch_url: URL.into(),
        target: "capsule.test:1965".into(),
        pinned: "11".repeat(32),
        seen: "22".repeat(32),
    });
    node
}

#[test]
fn an_input_for_a_page_with_a_tile_is_a_tile_ask() {
    let mut app = App::test_stub();
    let node = input_asked(&mut app, true);
    assert!(app.member_tile_open(node));
    assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 1);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 0);
}

#[test]
fn an_input_for_a_page_with_no_tile_is_a_window_ask_the_band_can_show() {
    let mut app = App::test_stub();
    let node = input_asked(&mut app, false);
    assert!(!app.member_tile_open(node));
    assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 0);
    let band = app.asks.band(AskAnchor::Window(0)).expect("under the bar");
    assert_eq!(band.name, "input");
    assert!(band.line.is_some());
    assert!(!app.asks.blocks_page_input(node), "a window Ask blocks no tile");
}

#[test]
fn answering_a_window_ask_reaches_the_same_page_action() {
    let mut app = App::test_stub();
    let node = input_asked(&mut app, false);
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Window(0)));
    app.update(Action::Ask(AskAction::Insert("two words".into())));
    let effects = app.update(Action::Ask(AskAction::Commit));
    assert!(app.asks.is_empty());
    let target = "gemini://capsule.test/search?two%20words";
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::FetchPage { node: actual, url, .. } if *actual == node && url == target
    )));
}

#[test]
fn escape_rejects_a_window_ask_only_when_it_has_the_keys() {
    let mut app = App::test_stub();
    let node = trust_asked(&mut app, false);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
    // Keys elsewhere: Escape and the address line leave it pending.
    app.asks.blur();
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(!effects.contains(&Effect::CloseContent { node }));
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarClose);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
    assert_eq!(app.content.get(node), Some(&NodeContent::AwaitingTrust));
    // Keys on it: Escape rejects, as the tile Ask would.
    app.update(Action::Ask(AskAction::Focus(AskAnchor::Window(0))));
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(effects.contains(&Effect::CloseContent { node }));
    assert!(app.asks.is_empty());
}

#[test]
fn a_window_ask_stays_where_it_opened_when_the_page_gets_a_tile() {
    let mut app = App::test_stub();
    let node = input_asked(&mut app, false);
    app.update(Action::ReadGraphMember(node));
    assert!(app.member_tile_open(node));
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
    assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 0);
}
