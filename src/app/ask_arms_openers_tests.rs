// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The six conversations that used to take over the address line, now Asks.

use uuid::Uuid;

use super::super::App;
use crate::action::{Action, Effect, Update};
use crate::ask::{AskAction, AskAnchor, AskKind};
use crate::content::NodeContent;
use crate::reading_view::ReadTarget;

const OWNER: &str = "gemini://capsule.test/start";

/// A page open in a reading tile whose fetch is awaiting a trust answer.
fn trust_asked(app: &mut App, url: &str) -> Uuid {
    app.update(Action::OpenAddress(url.into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(node));
    app.content.note_requested(node);
    let request = app.content.active_fetch(node).unwrap();
    app.apply_update(Update::GeminiCertificateChanged {
        request,
        node,
        url: url.into(),
        fetch_url: url.into(),
        target: "capsule.test:1965".into(),
        pinned: "11".repeat(32),
        seen: "22".repeat(32),
    });
    node
}

fn pending(app: &App, node: Uuid) -> bool {
    app.asks.queued(AskAnchor::Tile(node)) == 1
        && app.content.get(node) == Some(&NodeContent::AwaitingTrust)
}

#[test]
fn a_trust_ask_opens_on_its_tile_and_survives_the_address_line_tab_switches_and_stray_escapes() {
    let mut app = App::test_stub();
    let node = trust_asked(&mut app, OWNER);
    assert!(matches!(
        app.asks.active(AskAnchor::Tile(node)).map(|ask| &ask.kind),
        Some(AskKind::GeminiTrust(_))
    ));
    assert!(!app.omnibar.open, "the address line is not involved");

    // Ctrl+L and Ctrl+K.
    for command in [false, true] {
        let effects = app.update(Action::OmnibarOpen { command });
        assert!(!effects.contains(&Effect::CloseContent { node }));
        assert!(pending(&app, node));
        app.update(Action::OmnibarClose);
        assert!(pending(&app, node));
    }

    // A tab switch.
    let other = Uuid::new_v4();
    app.update(Action::WorkbenchActivate(other));
    assert!(pending(&app, node));

    // Escape while the keys are elsewhere.
    app.asks.blur();
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(!effects.contains(&Effect::CloseContent { node }));
    assert!(pending(&app, node));
}

#[test]
fn escape_on_the_focused_trust_ask_rejects_it_and_fails_the_page() {
    let mut app = App::test_stub();
    let node = trust_asked(&mut app, OWNER);
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(node)));

    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(effects.contains(&Effect::CloseContent { node }));
    assert!(app.asks.is_empty());
    assert!(matches!(
        app.content.get(node),
        Some(NodeContent::Failed(reason)) if reason == "certificate change rejected"
    ));
}

#[test]
fn closing_the_tile_rejects_its_trust_ask() {
    let mut app = App::test_stub();
    let node = trust_asked(&mut app, OWNER);
    let pane = app.active_pane.unwrap();

    let effects = app.close_reading_view(ReadTarget { pane, member: node });
    assert!(effects.contains(&Effect::CloseContent { node }));
    assert!(app.asks.is_empty());
    assert!(matches!(
        app.content.get(node),
        Some(NodeContent::Failed(_))
    ));
}

#[test]
fn two_tiles_each_hold_their_own_trust_ask() {
    let mut app = App::test_stub();
    let first = trust_asked(&mut app, OWNER);
    let second = trust_asked(&mut app, "gemini://other.test/start");
    assert_ne!(first, second);
    assert_eq!(app.asks.len(), 2);
    assert!(pending(&app, first));
    assert!(pending(&app, second));
    assert!(app.asks.blocks_page_input(first) && app.asks.blocks_page_input(second));

    // Answering one leaves the other pending.
    app.update(Action::Ask(AskAction::Focus(AskAnchor::Tile(second))));
    app.update(Action::Ask(AskAction::Insert("trust".into())));
    let effects = app.update(Action::Ask(AskAction::Commit));
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::ReplaceGeminiTrust { node, .. } if *node == second))
    );
    assert!(pending(&app, first));
    assert_eq!(app.asks.queued(AskAnchor::Tile(second)), 0);
}

#[test]
fn a_smolweb_input_ask_commits_its_line_as_the_page_query() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("gemini://capsule.test/search".into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.content.note_requested(node);
    let request = app.content.active_fetch(node).unwrap();
    app.apply_update(Update::SmolwebInputRequested {
        request,
        node,
        url: "gemini://capsule.test/search".into(),
        input_url: "gemini://capsule.test/search".into(),
        prompt: "Search terms".into(),
        sensitive: false,
    });
    app.update(Action::Ask(AskAction::Insert("two words".into())));
    // The address line, opened over it, leaves the Ask and its line alone.
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarClose);
    // The page has no tile, so its Ask waits under the bar (D52).
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);

    app.update(Action::Ask(AskAction::Focus(AskAnchor::Window(0))));
    let effects = app.update(Action::Ask(AskAction::Commit));
    let target = "gemini://capsule.test/search?two%20words";
    assert!(effects.iter().any(|effect| matches!(
        effect,
        Effect::FetchPage { node: actual, url, .. } if *actual == node && url == target
    )));
    assert!(app.asks.is_empty());
}

fn submission_result(app: &mut App, source: Option<Uuid>) {
    app.active_smolweb_submission = Some(7);
    app.apply_update(Update::SmolwebSubmitted {
        request: 7,
        source,
        target: "titan://capsule.test/up".into(),
        result: Err("refused".into()),
    });
}

#[test]
fn a_submission_result_anchors_to_the_submitting_tile_and_falls_back_to_the_window() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("gemini://capsule.test/page".into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(node));
    submission_result(&mut app, Some(node));
    assert!(matches!(
        app.asks.active(AskAnchor::Tile(node)).map(|ask| &ask.kind),
        Some(AskKind::SmolwebSubmissionResult(result)) if result.message == "failed: refused"
    ));
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 0);

    // The tile is gone by the time the next one comes back.
    let pane = app.active_pane.unwrap();
    app.close_reading_view(ReadTarget { pane, member: node });
    assert!(app.asks.is_empty());
    submission_result(&mut app, Some(node));
    assert!(matches!(
        app.asks.active(AskAnchor::Window(0)).map(|ask| &ask.kind),
        Some(AskKind::SmolwebSubmissionResult(_))
    ));
}

#[test]
fn a_titan_submission_follows_its_stages_on_one_ask_and_ends_in_a_result_there() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("titan://capsule.test/up".into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    // No tile shows the page (as when started from the Map), so the Ask is a
    // window Ask (D52) and answers to the same page.
    assert!(!app.member_tile_open(node));
    let anchor = AskAnchor::Window(0);
    let id = app.asks.active(anchor).unwrap().id;

    for text in ["body", "text/gemini", "", "send"] {
        app.update(Action::Ask(AskAction::Insert(text.into())));
        app.update(Action::Ask(AskAction::Commit));
        assert_eq!(app.asks.queued(anchor), 1);
        assert_eq!(app.asks.active(anchor).unwrap().id, id);
    }
    assert!(matches!(
        app.asks.active(anchor).map(|ask| &ask.kind),
        Some(AskKind::SmolwebSubmissionResult(_))
    ));

    // Enter on the result closes it and cancels what is still in flight.
    let request = app.active_smolweb_submission;
    assert!(request.is_some());
    app.update(Action::Ask(AskAction::Commit));
    assert!(app.asks.is_empty());
}

#[test]
fn a_dropped_file_submission_with_no_page_waits_under_the_window_bar() {
    let mut app = App::test_stub();
    app.update(Action::BeginSmolwebSubmission {
        source: None,
        target: "titan://capsule.test/up".into(),
    });
    assert_eq!(app.asks.queued(AskAnchor::Window(0)), 1);
    assert!(app.submission_body_ask().is_some());
}
