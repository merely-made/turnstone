// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use uuid::Uuid;

use super::{AskAnchor, AskKind, AskLine, AskRejection, AskStore, DecisionAsk};
use crate::content::NodeContent;
use crate::ui::{GeminiTrustPrompt, PlacePrompt, SmolwebInputPrompt, SmolwebSubmissionResult};
use crate::user_agent_decision::{PendingUserAgentDecision, UserAgentRequestKey};

fn input(node: Uuid, prompt: &str, sensitive: bool) -> AskKind {
    AskKind::SmolwebInput(SmolwebInputPrompt {
        node,
        requested_url: "gemini://capsule.test/ask".into(),
        input_url: "gemini://capsule.test/ask".into(),
        prompt: prompt.into(),
        sensitive,
    })
}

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

fn permission(node: Uuid, id: u64) -> AskKind {
    AskKind::Decision(DecisionAsk::new(PendingUserAgentDecision::Permission {
        request: UserAgentRequestKey::new(node, inker::UserAgentRequestId::new(id)),
        origin: "https://example.test".into(),
        descriptors: vec![inker::PermissionDescriptor::Camera],
    }))
}

#[test]
fn asks_on_one_tile_wait_first_in_first_out_with_a_count() {
    let tile = Uuid::from_u128(1);
    let mut store = AskStore::default();
    let first = store.open_at_member(input(tile, "Name", false), 0);
    let second = store.open_at_member(trust(tile), 0);
    let anchor = AskAnchor::Tile(tile);

    assert_eq!(store.active(anchor).map(|ask| ask.id), Some(first));
    assert_eq!(store.queued(anchor), 2);
    assert_eq!(store.count_label(anchor).as_deref(), Some("1 of 2"));

    assert_eq!(store.resolve(first).map(|ask| ask.id), Some(first));
    assert_eq!(store.active(anchor).map(|ask| ask.id), Some(second));
    assert_eq!(store.count_label(anchor), None);

    assert!(store.resolve(second).is_some());
    assert!(store.is_empty());
    assert_eq!(store.resolve(second), None);
}

#[test]
fn each_tile_and_the_window_hold_their_own_ask() {
    let (left, right) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut store = AskStore::default();
    let on_left = store.open_at_member(input(left, "Left", false), 0);
    let on_right = store.open_at_member(input(right, "Right", false), 0);
    let on_window = store.open_at_member(AskKind::Place(PlacePrompt::Join), 0);

    assert_eq!(store.len(), 3);
    assert_eq!(
        store.anchors().collect::<Vec<_>>(),
        vec![
            AskAnchor::Window(0),
            AskAnchor::Tile(left),
            AskAnchor::Tile(right)
        ]
    );
    assert_eq!(
        store.active(AskAnchor::Tile(left)).map(|ask| ask.id),
        Some(on_left)
    );
    assert_eq!(
        store.active(AskAnchor::Tile(right)).map(|ask| ask.id),
        Some(on_right)
    );
    assert_eq!(
        store.active(AskAnchor::Window(0)).map(|ask| ask.id),
        Some(on_window)
    );
    assert!(store.blocks_page_input(left));
    assert!(!store.blocks_page_input(Uuid::from_u128(3)));
}

#[test]
fn a_typed_line_stays_with_its_ask_while_another_takes_the_keys() {
    let (left, right) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut store = AskStore::default();
    store.open_at_member(input(left, "Left", false), 0);
    store.open_at_member(input(right, "Right", false), 0);

    assert!(store.focus(AskAnchor::Tile(left)));
    store.focused_mut().unwrap().line.insert_str("half");
    assert!(store.focus(AskAnchor::Tile(right)));
    store.focused_mut().unwrap().line.insert_str("other");

    assert_eq!(
        store.active(AskAnchor::Tile(left)).unwrap().line.text(),
        "half"
    );
    assert_eq!(store.focused().unwrap().line.text(), "other");
}

#[test]
fn opening_the_omnibar_leaves_every_ask_pending() {
    let tile = Uuid::from_u128(1);
    let mut store = AskStore::default();
    let id = store.open_at_member(trust(tile), 0);
    assert!(store.focus(AskAnchor::Tile(tile)));

    // The Omnibar taking the keys is a blur and nothing else.
    assert!(store.blur());
    assert_eq!(store.focused(), None);
    assert_eq!(
        store.active(AskAnchor::Tile(tile)).map(|ask| ask.id),
        Some(id)
    );

    // Escape with no Ask focused rejects nothing.
    assert_eq!(store.reject_focused(), None);
    assert_eq!(store.len(), 1);
}

#[test]
fn escape_rejects_the_focused_ask_and_no_other() {
    let (left, right) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut store = AskStore::default();
    let on_left = store.open_at_member(trust(left), 0);
    let on_right = store.open_at_member(trust(right), 0);
    assert!(store.focus(AskAnchor::Tile(left)));

    let rejected = store.reject_focused().expect("the focused Ask");
    assert_eq!(rejected.id, on_left);
    assert_eq!(
        rejected.kind.rejection(),
        AskRejection::FailContent {
            node: left,
            awaiting: NodeContent::AwaitingTrust,
            reason: "certificate change rejected",
        }
    );
    assert_eq!(store.focused_anchor(), None);
    assert_eq!(
        store.active(AskAnchor::Tile(right)).map(|ask| ask.id),
        Some(on_right)
    );
}

#[test]
fn focus_passes_to_the_next_ask_on_the_same_anchor() {
    let tile = Uuid::from_u128(1);
    let mut store = AskStore::default();
    let first = store.open_at_member(input(tile, "One", false), 0);
    let second = store.open_at_member(input(tile, "Two", false), 0);
    assert!(store.focus(AskAnchor::Tile(tile)));

    assert!(store.resolve(first).is_some());
    assert_eq!(store.focused().map(|ask| ask.id), Some(second));
}

#[test]
fn closing_a_tile_hands_back_its_asks_oldest_first_and_spares_the_rest() {
    let (closing, kept) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut store = AskStore::default();
    let first = store.open_at_member(input(closing, "One", false), 0);
    let second = store.open_at_member(trust(closing), 0);
    let other = store.open_at_member(trust(kept), 0);
    assert!(store.focus(AskAnchor::Tile(closing)));

    let rejected = store.close_tile(closing);
    assert_eq!(
        rejected.iter().map(|ask| ask.id).collect::<Vec<_>>(),
        vec![first, second]
    );
    assert_eq!(store.focused_anchor(), None);
    assert!(!store.blocks_page_input(closing));
    assert_eq!(
        store.active(AskAnchor::Tile(kept)).map(|ask| ask.id),
        Some(other)
    );
    assert!(store.close_tile(closing).is_empty());
}

#[test]
fn focus_is_refused_where_nothing_waits() {
    let mut store = AskStore::default();
    assert!(!store.focus(AskAnchor::Window(0)));
    assert!(!store.blur());
}

#[test]
fn one_engine_request_is_one_ask() {
    let tile = Uuid::from_u128(1);
    let mut store = AskStore::default();
    let first = store.open_at_member(permission(tile, 7), 0);
    let again = store.open_at_member(permission(tile, 7), 0);
    let next = store.open_at_member(permission(tile, 8), 0);

    assert_eq!(first, again);
    assert_ne!(first, next);
    assert_eq!(store.queued(AskAnchor::Tile(tile)), 2);

    let request = UserAgentRequestKey::new(tile, inker::UserAgentRequestId::new(7));
    let removed = store.resolve_request(request).expect("the queued request");
    assert_eq!(
        removed.kind.rejection(),
        AskRejection::DismissPermission(request)
    );
    assert_eq!(store.resolve_request(request), None);
}

#[test]
fn a_result_goes_to_its_tile_while_open_and_to_the_window_after() {
    let tile = Uuid::from_u128(1);
    let result = || {
        AskKind::SmolwebSubmissionResult(SmolwebSubmissionResult {
            target: "titan://capsule.test/up".into(),
            message: "accepted".into(),
        })
    };
    assert_eq!(result().anchor(0), AskAnchor::Window(0));
    assert_eq!(
        AskAnchor::for_member(Some(tile), |_| true, 0),
        AskAnchor::Tile(tile)
    );
    assert_eq!(
        AskAnchor::for_member(Some(tile), |_| false, 0),
        AskAnchor::Window(0)
    );
    assert_eq!(AskAnchor::for_member(None, |_| true, 0), AskAnchor::Window(0));

    let mut store = AskStore::default();
    let id = store.open(AskAnchor::Tile(tile), result());
    assert!(store.move_to_window(id, 0));
    assert_eq!(store.active(AskAnchor::Window(0)).map(|ask| ask.id), Some(id));
    assert_eq!(store.get(id).map(|ask| ask.anchor), Some(AskAnchor::Window(0)));
    assert!(!store.blocks_page_input(tile));
}

#[test]
fn a_sensitive_line_is_shown_as_bullets_and_never_printed() {
    let tile = Uuid::from_u128(1);
    let mut store = AskStore::default();
    store.open_at_member(input(tile, "Secret", true), 0);
    let ask = store.active_mut(AskAnchor::Tile(tile)).unwrap();
    ask.line.insert_str("p\u{00e4}ss");

    assert!(ask.kind.masked());
    assert_eq!(ask.presented_line(), "\u{2022}".repeat(4));
    assert_eq!(ask.line.presented_cursor(true), 4 * '\u{2022}'.len_utf8());
    assert!(!format!("{ask:?}").contains("\u{00e4}ss"));
    assert_eq!(
        ask.kind.prompt_lines(),
        vec!["Sensitive input \u{00b7} Secret \u{00b7} Enter to submit".to_string()]
    );
}

#[test]
fn a_line_edits_at_its_caret_on_char_boundaries() {
    let mut line = AskLine::default();
    assert!(!line.backspace());
    assert!(line.insert_str("na\u{00ef}ve"));
    assert!(line.move_left());
    assert!(line.move_left());
    assert!(line.backspace());
    assert_eq!(line.text(), "nave");
    assert!(line.move_home());
    assert!(line.delete());
    assert_eq!(line.text(), "ave");
    assert!(line.move_end());
    assert!(!line.move_right());
    assert!(!line.delete());
    line.set("text/gemini");
    assert_eq!(line.cursor(), "text/gemini".len());
    assert_eq!(line.take(), "text/gemini");
    assert!(line.is_empty());
    assert_eq!(line.cursor(), 0);
}

#[test]
fn only_typed_kinds_take_a_line_and_the_trust_ask_says_what_to_type() {
    let tile = Uuid::from_u128(1);
    assert!(trust(tile).takes_line());
    assert!(!permission(tile, 1).takes_line());
    assert_eq!(
        trust(tile).prompt_lines().last().map(String::as_str),
        Some("Type trust and press Enter to replace the pin")
    );
    assert_eq!(AskKind::Place(PlacePrompt::Join).member(), None);
    assert_eq!(
        AskKind::Place(PlacePrompt::Join).rejection(),
        AskRejection::Nothing
    );
}

#[test]
fn the_band_shows_the_prompt_the_hidden_line_the_count_and_who_holds_the_keys() {
    let (left, right) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut store = AskStore::default();
    store.open_at_member(input(left, "Password", true), 0);
    store.open_at_member(trust(left), 0);
    store.open_at_member(trust(right), 0);
    let anchor = AskAnchor::Tile(left);
    assert!(store.focus(anchor));
    store.focused_mut().unwrap().line.insert_str("abc");

    let band = store.band(anchor).unwrap();
    let bullets = "\u{2022}".repeat(3);
    assert_eq!(band.lines.len(), 1);
    assert!(band.lines[0].contains("Password"));
    assert_eq!(band.line.as_deref(), Some(bullets.as_str()));
    assert_eq!(band.line_at_caret(), Some((bullets.as_str(), "")));
    assert_eq!(band.count.as_deref(), Some("1 of 2"));
    assert!(band.focused);
    assert_eq!(band.rows(), 2);
    assert!(!band.spoken().contains("abc"));

    let other = store.band(AskAnchor::Tile(right)).unwrap();
    assert!(!other.focused);
    assert_eq!(other.count, None);
    assert_eq!(other.rows(), other.lines.len() + 1);
    assert_eq!(store.band_rows(AskAnchor::Window(0)), 0);
}

#[test]
fn changed_certificate_prompt_exposes_both_complete_fingerprints() {
    let pinned = "11".repeat(32);
    let seen = "22".repeat(32);
    let kind = AskKind::GeminiTrust(crate::ui::GeminiTrustPrompt {
        node: uuid::Uuid::new_v4(),
        requested_url: "gemini://capsule.test/start".into(),
        fetch_url: "gemini://capsule.test/private".into(),
        target: "capsule.test".into(),
        pinned: pinned.clone(),
        seen: seen.clone(),
    });
    let lines = kind.prompt_lines();
    assert_eq!(lines.len(), 4);
    assert!(lines.contains(&format!("Pinned: {pinned}")));
    assert!(lines.contains(&format!("Presented: {seen}")));
}
