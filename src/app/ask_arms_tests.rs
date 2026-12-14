// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use uuid::Uuid;

use super::super::App;
use crate::action::{Action, Effect};
use crate::ask::{AskAction, AskAnchor, AskKind};
use crate::content::NodeContent;
use crate::ui::SmolwebInputPrompt;

impl App {
    /// Read `address` into a tile in front of its stack and return its node.
    /// An Ask on that node is drawn, so it can hold the keys (synthesis D64).
    pub(crate) fn open_tile_in_front(&mut self, address: &str) -> Uuid {
        self.update(Action::OpenAddress(address.into()));
        let node = self
            .graph_runtimes
            .focused_member()
            .expect("opening an address focuses its node");
        self.update(Action::ReadGraphMember(node));
        assert!(self.ask_anchor_drawn(AskAnchor::Tile(node)));
        node
    }

    /// Two pages, each in front of its own stack and side by side. Returns
    /// (left, right); an Ask on either is drawn.
    pub(crate) fn open_side_by_side_tiles(&mut self) -> (Uuid, Uuid) {
        let left = self.open_tile_in_front("gemini://capsule.test/left");
        let right = self.open_tile_in_front("gemini://capsule.test/right");
        self.update(Action::WorkbenchSplitOut {
            dragged: right,
            axis: crate::action::WbAxis::Row,
            after: true,
        });
        assert!(self.ask_anchor_drawn(AskAnchor::Tile(left)));
        assert!(self.ask_anchor_drawn(AskAnchor::Tile(right)));
        (left, right)
    }

    /// Type `text` into the Ask that holds the keys and press Enter.
    pub(crate) fn answer_ask(&mut self, text: &str) -> Vec<Effect> {
        self.asks
            .focused_mut()
            .expect("an Ask holds the keys")
            .line
            .set(text);
        self.update(Action::Ask(AskAction::Commit))
    }

    /// Whether the window's Ask is this place question.
    pub(crate) fn place_prompt_open(&self, prompt: crate::ui::PlacePrompt) -> bool {
        matches!(
            self.asks.active(AskAnchor::Window(0)).map(|ask| &ask.kind),
            Some(AskKind::Place(open)) if *open == prompt
        )
    }
}

fn input(node: Uuid) -> AskKind {
    AskKind::SmolwebInput(SmolwebInputPrompt {
        node,
        requested_url: "gemini://capsule.test/search".into(),
        input_url: "gemini://capsule.test/search".into(),
        prompt: "Search for".into(),
        sensitive: false,
    })
}

fn awaiting_input(app: &mut App) -> Uuid {
    let node = Uuid::new_v4();
    awaiting_input_on(app, node);
    node
}

fn awaiting_input_on(app: &mut App, node: Uuid) {
    app.content.note_awaiting_input(node);
    app.open_ask(AskAnchor::Tile(node), input(node));
}

#[test]
fn an_ask_takes_the_keys_when_it_opens_and_typing_reaches_its_line() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("gemini://capsule.test/search");
    awaiting_input_on(&mut app, node);
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(node)));

    app.update(Action::Ask(AskAction::Insert("lichen".into())));
    app.update(Action::Ask(AskAction::Backspace));
    assert_eq!(
        app.asks.focused().map(|ask| ask.line.text().to_string()),
        Some("liche".into())
    );
    assert!(app.omnibar.text.is_empty(), "the address line is untouched");
}

#[test]
fn opening_the_address_line_leaves_the_ask_pending_and_takes_its_keys() {
    let mut app = App::test_stub();
    let node = awaiting_input(&mut app);

    for command in [false, true] {
        let effects = app.update(Action::OmnibarOpen { command });
        assert!(!effects.contains(&Effect::CloseContent { node }));
        assert_eq!(app.asks.focused_anchor(), None);
        assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 1);
        assert_eq!(app.content.get(node), Some(&NodeContent::AwaitingInput));

        // Escape lands on the address line, not on the Ask.
        app.update(Action::Ask(AskAction::Reject));
        assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 1);
        app.update(Action::OmnibarClose);
        assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 1);
        assert_eq!(app.content.get(node), Some(&NodeContent::AwaitingInput));
    }
}

#[test]
fn escape_rejects_only_the_focused_ask() {
    let mut app = App::test_stub();
    let (left, right) = app.open_side_by_side_tiles();
    awaiting_input_on(&mut app, left);
    awaiting_input_on(&mut app, right);
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(left)));

    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(effects.contains(&Effect::CloseContent { node: left }));
    assert_eq!(app.asks.queued(AskAnchor::Tile(left)), 0);
    assert_eq!(app.asks.queued(AskAnchor::Tile(right)), 1);
    assert_eq!(app.content.get(right), Some(&NodeContent::AwaitingInput));

    // Nothing holds the keys now, so a second Escape rejects nothing.
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(!effects.contains(&Effect::CloseContent { node: right }));
    assert_eq!(app.asks.queued(AskAnchor::Tile(right)), 1);

    app.update(Action::Ask(AskAction::Focus(AskAnchor::Tile(right))));
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(effects.contains(&Effect::CloseContent { node: right }));
    assert!(app.asks.is_empty());
}

#[test]
fn closing_a_tile_rejects_its_asks_and_no_other() {
    let mut app = App::test_stub();
    let closing = awaiting_input(&mut app);
    let kept = awaiting_input(&mut app);

    let effects = app.reject_asks_on_tile(closing);
    assert_eq!(effects, vec![Effect::CloseContent { node: closing }]);
    assert_eq!(app.asks.queued(AskAnchor::Tile(kept)), 1);
    assert_eq!(app.content.get(kept), Some(&NodeContent::AwaitingInput));
}

#[test]
fn a_session_change_rejects_tile_asks_and_keeps_window_asks() {
    let mut app = App::test_stub();
    let tile = awaiting_input(&mut app);
    let session = app.session_id;
    app.open_ask(AskAnchor::Window(0), AskKind::RenameSession(session));

    let effects = app.reject_session_asks();
    assert_eq!(effects, vec![Effect::CloseContent { node: tile }]);
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);

    assert!(app.reject_asks_on_window(0).is_empty());
    assert!(app.asks.is_empty());
}

#[test]
fn an_ask_opening_behind_the_address_line_does_not_take_the_keys() {
    let mut app = App::test_stub();
    app.update(Action::OmnibarOpen { command: false });
    let node = awaiting_input(&mut app);
    assert_eq!(app.asks.focused_anchor(), None);
    assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 1);
}
