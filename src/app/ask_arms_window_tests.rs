// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The two prompts no tile owns, rename and Place, as window Asks (D36).

use uuid::Uuid;

use super::super::App;
use crate::action::{Action, Effect};
use crate::ask::{AskAction, AskAnchor, AskKind};
use crate::ui::{PlacePrompt, SmolwebInputPrompt};

fn tile_ask(node: Uuid) -> AskKind {
    AskKind::SmolwebInput(SmolwebInputPrompt {
        node,
        requested_url: "gemini://capsule.test/search".into(),
        input_url: "gemini://capsule.test/search".into(),
        prompt: "Search for".into(),
        sensitive: false,
    })
}

#[test]
fn rename_and_place_open_under_the_bar_and_take_the_keys() {
    let mut app = App::test_stub();
    app.update(Action::BeginRenameSession);
    let window = AskAnchor::Window(0);
    assert_eq!(app.asks.focused_anchor(), Some(window));
    assert!(!app.omnibar.open);

    app.update(Action::BeginFoundPlace);
    assert_eq!(app.asks.queued(window), 2);
    assert_eq!(app.asks.count_label(window).as_deref(), Some("1 of 2"));
    let band = app.asks.band(window).unwrap();
    assert_eq!(band.name, "rename session");
    assert!(band.line.is_some(), "it takes a typed line");
}

#[test]
fn escape_on_a_place_ask_lowers_nothing_and_enter_lowers_its_action() {
    let mut app = App::test_stub();
    app.update(Action::BeginFoundPlace);
    assert!(app.place_prompt_open(PlacePrompt::FoundPlace));
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(app.asks.is_empty());
    assert!(!effects.iter().any(|e| matches!(e, Effect::FoundPlace { .. })));

    app.update(Action::BeginFoundPlace);
    let effects = app.answer_ask("Hearth");
    assert!(app.asks.is_empty());
    assert!(effects
        .iter()
        .any(|e| matches!(e, Effect::FoundPlace { name, .. } if name == "Hearth")));
}

#[test]
fn a_place_prompt_that_cannot_succeed_never_opens() {
    let mut app = App::test_stub();
    app.update(Action::BeginExportPlaceCard);
    assert!(app.asks.is_empty(), "this session is not in a place");
}

#[test]
fn the_address_line_leaves_a_window_ask_pending() {
    let mut app = App::test_stub();
    app.update(Action::BeginRenameSession);
    app.update(Action::OmnibarOpen { command: false });
    assert!(app.omnibar.open);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
    assert_eq!(app.asks.focused_anchor(), None, "the line has the keys");
    app.update(Action::OmnibarClose);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
}

#[test]
fn a_session_change_drops_tile_asks_and_place_questions_but_not_a_rename() {
    let mut app = App::test_stub();
    let node = Uuid::new_v4();
    app.open_ask(AskAnchor::Tile(node), tile_ask(node));
    app.update(Action::BeginRenameSession);
    app.open_window_ask(AskKind::Place(PlacePrompt::Join));
    assert_eq!(app.asks.len(), 3);

    app.reject_session_asks();
    assert_eq!(app.asks.len(), 1);
    assert!(matches!(
        app.asks.active(AskAnchor::Window(0)).map(|ask| &ask.kind),
        Some(AskKind::RenameSession(_))
    ));
}

#[test]
fn closing_a_window_rejects_its_asks_only() {
    let mut app = App::test_stub();
    app.open_ask(AskAnchor::Window(1), AskKind::RenameSession(app.session_id));
    app.open_ask(AskAnchor::Window(0), AskKind::Place(PlacePrompt::Join));
    app.reject_asks_on_window(1);
    assert_eq!(app.asks.queued(AskAnchor::Window(1)), 0);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
}
