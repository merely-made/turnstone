// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn hest_keyboard_command_reaches_the_reducer_and_reports_model_completion() {
    let mut app = crate::app::App::test_stub();
    let action = canvas_shortcut_action(&WinitKey::Character("i".into()), false).unwrap();
    let invocation = app.command_invocation(&action).unwrap();
    assert_eq!(invocation.id, "Toggle isometric view");
    let before = app.graph_runtimes.is_isometric();
    let (effects, outcome) = app.invoke_command(&invocation);
    assert_eq!(effects, vec![crate::action::Effect::Redraw]);
    assert_eq!(app.graph_runtimes.is_isometric(), !before);
    assert_eq!(outcome, Some(cambium::Outcome::Done));
}

/// The content scroll-key mapping: the page-scroll keys map, Space pages
/// (down, or up with Shift — the browser convention), and a non-scroll key
/// declines so the caller lets it fall through to the Action path.
#[test]
fn content_scroll_keys_map_page_navigation() {
    let named = |n| WinitKey::Named(n);
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::PageDown), false),
        Some(SessionScrollKey::PageDown)
    );
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::PageUp), false),
        Some(SessionScrollKey::PageUp)
    );
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::Home), false),
        Some(SessionScrollKey::Home)
    );
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::End), false),
        Some(SessionScrollKey::End)
    );
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::ArrowDown), false),
        Some(SessionScrollKey::LineDown)
    );
    // Space pages down; Shift+Space pages up.
    let space = WinitKey::Character(" ".into());
    assert_eq!(
        content_scroll_key(&space, false),
        Some(SessionScrollKey::PageDown)
    );
    assert_eq!(
        content_scroll_key(&space, true),
        Some(SessionScrollKey::PageUp)
    );
    // A non-scroll key is not a content-scroll key: it must fall through to
    // become an Action (e.g. Delete forgets the node).
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::Delete), false),
        None
    );
    assert_eq!(
        content_scroll_key(&WinitKey::Character("i".into()), false),
        None
    );
}

/// The page-zoom chords, and the claim that keeps them off the page: a
/// focused surface must never also receive Ctrl+F or a zoom chord.
#[test]
fn page_zoom_chords_bind_the_browser_keys_and_are_claimed() {
    let member = uuid::Uuid::nil();
    let action =
        |value: &str| PageZoomChord::for_character(value).map(|chord| chord.action(member));
    assert_eq!(action("="), Some(Action::PageZoomIn { member }));
    assert_eq!(action("+"), Some(Action::PageZoomIn { member }));
    assert_eq!(action("-"), Some(Action::PageZoomOut { member }));
    assert_eq!(action("_"), Some(Action::PageZoomOut { member }));
    assert_eq!(action("0"), Some(Action::PageZoomReset { member }));
    assert_eq!(action("1"), None);
    assert_eq!(action("f"), None);

    for value in ["=", "+", "-", "_", "0", "f", "F"] {
        assert!(
            is_claimed_ctrl_chord(&WinitKey::Character(value.into())),
            "ctrl+{value} is claimed before the page sees it"
        );
    }
    assert!(!is_claimed_ctrl_chord(&WinitKey::Character("1".into())));
    // The browser chords are configured, and asked through `browser_command`.
    assert!(!is_claimed_ctrl_chord(&WinitKey::Character("l".into())));
    assert!(!is_claimed_ctrl_chord(&WinitKey::Named(
        WinitNamedKey::PageDown
    )));
}

/// One table serves Map, a page and a pane (D12), and a held Ctrl never
/// falls through to Map's plain keys.
#[test]
fn browser_chords_bind_the_conventional_keys() {
    use crate::shell_services::{BrowserChords, BrowserCommand::*, KeyChord};
    let chords = BrowserChords::default();
    let run = |chords: &BrowserChords, key: &WinitKey, ctrl, alt, shift| {
        browser_chord::key_chord(key, ctrl, alt, shift).and_then(|chord| chords.command_for(chord))
    };
    let ctrl = |value: &str| run(&chords, &WinitKey::Character(value.into()), true, false, false);
    for (value, chord) in [
        ("l", Address),
        ("k", Commands),
        ("r", Reload),
        ("t", NewTile),
        ("w", CloseTile),
        ("n", NewWindow),
        ("d", Keep),
        ("h", History),
        ("j", Downloads),
        ("T", NewTile),
    ] {
        assert_eq!(ctrl(value), Some(chord), "ctrl+{value}");
    }
    assert_eq!(ctrl("f"), None, "find keeps its own lane");
    assert_eq!(ctrl("1"), None);

    let named = |key, ctrl, alt, shift| run(&chords, &WinitKey::Named(key), ctrl, alt, shift);
    assert_eq!(named(WinitNamedKey::F5, false, false, false), Some(Reload));
    assert_eq!(named(WinitNamedKey::Tab, true, false, false), Some(NextTile));
    assert_eq!(named(WinitNamedKey::Tab, true, false, true), Some(PreviousTile));
    assert_eq!(named(WinitNamedKey::Tab, false, false, false), None);
    assert_eq!(named(WinitNamedKey::ArrowLeft, false, true, false), Some(Back));
    assert_eq!(named(WinitNamedKey::ArrowRight, false, true, false), Some(Forward));
    assert_eq!(named(WinitNamedKey::ArrowLeft, false, false, false), None);

    let key = WinitKey::Character("t".into());
    assert_eq!(run(&chords, &key, false, false, false), None);
    assert_eq!(run(&chords, &key, true, true, false), None, "AltGr");
    assert_eq!(run(&chords, &key, true, false, true), None, "reopen");

    // A rebound command answers to its new chord and no longer to the old (D24).
    let mut rebound = chords.clone();
    rebound.set(History, KeyChord::parse_list("ctrl+y").unwrap());
    let h = WinitKey::Character("h".into());
    let y = WinitKey::Character("y".into());
    assert_eq!(run(&rebound, &h, true, false, false), None);
    assert_eq!(run(&rebound, &y, true, false, false), Some(History));
    assert_eq!(canvas_shortcut_action(&WinitKey::Character("h".into()), true), None);
    assert_eq!(
        canvas_shortcut_action(&WinitKey::Character("h".into()), false),
        Some(Action::ToggleHeightByDegree)
    );
}
