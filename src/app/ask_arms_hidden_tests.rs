// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A hidden Ask never holds the keys (synthesis D64): an Ask on a tab that is
//! not the front tab of its stack waits there, unanswered and unfocused, until
//! the person brings that tab forward.

use uuid::Uuid;

use super::super::App;
use crate::action::{Action, Update};
use crate::ask::{AskAction, AskAnchor, AskKind};

/// Two pages read into one stack, the second in front. Returns (back, front).
fn two_tabs(app: &mut App) -> (Uuid, Uuid) {
    app.update(Action::OpenAddress("gemini://capsule.test/a".into()));
    let back = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(back));
    app.update(Action::OpenAddress("gemini://capsule.test/b".into()));
    let front = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(front));
    (back, front)
}

fn permission(app: &mut App, node: Uuid, id: u64) {
    app.apply_update(Update::PermissionRequested {
        node,
        id: inker::UserAgentRequestId::new(id),
        origin: "https://maps.example/path".into(),
        descriptors: vec![inker::PermissionDescriptor::Geolocation],
    });
}

/// A page input Ask (not a decision) on `node`.
fn input_asked(app: &mut App, node: Uuid) {
    app.content.note_requested(node);
    let request = app.content.active_fetch(node).unwrap();
    app.apply_update(Update::SmolwebInputRequested {
        request,
        node,
        url: "gemini://capsule.test/a".into(),
        input_url: "gemini://capsule.test/a".into(),
        prompt: "Search terms".into(),
        sensitive: false,
    });
}

#[test]
fn a_permission_ask_on_a_background_tab_waits_without_the_keys() {
    let mut app = App::test_stub();
    let (back, front) = two_tabs(&mut app);
    assert_ne!(back, front);
    permission(&mut app, back, 1);
    assert_eq!(app.asks.queued(AskAnchor::Tile(back)), 1);
    assert!(
        app.asks.focused().is_none(),
        "a hidden Ask holds the keys: {:?}",
        app.asks.focused_anchor()
    );
}

#[test]
fn a_page_input_ask_on_a_background_tab_is_queued_and_not_focused() {
    let mut app = App::test_stub();
    let (back, front) = two_tabs(&mut app);
    input_asked(&mut app, back);
    assert!(matches!(
        app.asks.active(AskAnchor::Tile(back)).map(|ask| &ask.kind),
        Some(AskKind::SmolwebInput(_))
    ));
    assert!(app.asks.focused().is_none());
    assert!(!app.ask_anchor_drawn(AskAnchor::Tile(back)));
    assert!(app.ask_anchor_drawn(AskAnchor::Tile(front)));
    assert!(app.ask_anchor_drawn(AskAnchor::Window(0)));
}

#[test]
fn bringing_the_tab_forward_gives_its_ask_the_keys() {
    let mut app = App::test_stub();
    let (back, _front) = two_tabs(&mut app);
    permission(&mut app, back, 1);
    assert!(app.asks.focused().is_none());
    app.update(Action::WorkbenchActivate(back));
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(back)));
    assert_eq!(app.asks.queued(AskAnchor::Tile(back)), 1);
}

#[test]
fn bringing_the_tab_forward_leaves_the_keys_with_the_address_line() {
    let mut app = App::test_stub();
    let (back, _front) = two_tabs(&mut app);
    permission(&mut app, back, 1);
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::WorkbenchActivate(back));
    assert!(app.asks.focused().is_none());
    app.update(Action::OmnibarClose);
    assert!(
        app.asks.focused().is_none(),
        "closing the address line is not a tab change"
    );
    assert_eq!(app.asks.queued(AskAnchor::Tile(back)), 1);
}

#[test]
fn bringing_the_tab_forward_leaves_the_keys_with_another_ask() {
    let mut app = App::test_stub();
    let (back, _front) = two_tabs(&mut app);
    permission(&mut app, back, 1);
    app.open_window_ask(AskKind::RenameSession(app.session_id));
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Window(0)));
    app.update(Action::WorkbenchActivate(back));
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Window(0)));
}

#[test]
fn a_focused_ask_gives_up_the_keys_when_its_tab_goes_behind_another() {
    let mut app = App::test_stub();
    let (back, front) = two_tabs(&mut app);
    permission(&mut app, back, 1);
    app.update(Action::WorkbenchActivate(back));
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(back)));
    assert!(app.asks.band(AskAnchor::Tile(front)).is_none());
    app.update(Action::WorkbenchActivate(front));
    assert!(app.asks.focused().is_none());
    assert_eq!(app.asks.queued(AskAnchor::Tile(back)), 1, "still queued");
    assert!(
        app.asks.band(AskAnchor::Tile(front)).is_none(),
        "the front tab shows no band"
    );
    assert!(app.asks.band(AskAnchor::Tile(back)).is_some());
}

#[test]
fn focus_on_a_hidden_tile_anchor_is_refused() {
    let mut app = App::test_stub();
    let (back, front) = two_tabs(&mut app);
    permission(&mut app, back, 1);
    app.update(Action::Ask(AskAction::Focus(AskAnchor::Tile(back))));
    assert!(app.asks.focused().is_none());
    // The front tab's Ask can be focused as before.
    permission(&mut app, front, 2);
    app.asks.blur();
    app.update(Action::Ask(AskAction::Focus(AskAnchor::Tile(front))));
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(front)));
}

#[test]
fn a_tab_with_a_waiting_ask_behind_another_is_marked() {
    let mut app = App::test_stub();
    let (back, front) = two_tabs(&mut app);
    assert!(!app.tab_waiting_ask(back));
    permission(&mut app, back, 1);
    assert!(app.tab_waiting_ask(back));
    assert!(!app.tab_waiting_ask(front), "a tab with no Ask is not marked");
    app.update(Action::WorkbenchActivate(back));
    assert!(!app.tab_waiting_ask(back), "the front tab shows its band instead");
}