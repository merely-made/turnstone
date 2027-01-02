use super::*;

#[test]
fn hest_keyboard_command_reaches_the_reducer_and_reports_model_completion() {
    let mut app = crate::app::App::test_stub();
    let action = canvas_shortcut_action(&WinitKey::Character("i".into()), false).unwrap();
    let invocation = app.command_invocation(&action).unwrap();
    assert_eq!(invocation.id, "turnstone:toggle-isometric");
    let catalog = app.command_catalog();
    let command = catalog.set.get(&invocation.id).unwrap();
    assert_eq!(command.label, "Toggle isometric view");
    let before = app.graph_runtimes.is_isometric();
    let (effects, outcome) = app.invoke_command(&invocation);
    assert_eq!(effects, vec![crate::action::Effect::Redraw]);
    assert_eq!(app.graph_runtimes.is_isometric(), !before);
    assert_eq!(outcome, Some(cambium::Outcome::Done));
}

#[test]
fn a_key_press_types_its_own_text_or_edits_the_line() {
    use cambium::{CaretMove, TextCommand};
    let held = |shift, control, alt, meta| inker::SessionModifiers {
        shift,
        control,
        alt,
        meta,
    };
    let none = held(false, false, false, false);
    let control = held(false, true, false, false);
    let letter = WinitKey::Character("e".into());

    let accented = KeyStroke {
        text: Some("é"),
        ..KeyStroke::new(&letter)
    };
    assert_eq!(accented.typed(none), Some("é"), "a dead key's text wins over its key");
    assert_eq!(KeyStroke::new(&letter).typed(none), Some("e"));
    assert_eq!(KeyStroke::new(&letter).typed(control), None);
    assert_eq!(KeyStroke::new(&letter).typed(held(false, false, false, true)), None);
    let option = KeyStroke::new(&letter).typed(held(false, false, true, false));
    assert_eq!(option.is_some(), cfg!(target_os = "macos"));
    let control_text = KeyStroke {
        text: Some("\u{5}"),
        ..KeyStroke::new(&letter)
    };
    assert_eq!(control_text.typed(none), None);

    let command = |key: WinitKey, modifiers| KeyStroke::new(&key).text_command(modifiers);
    let step = |movement, extend| Some(TextCommand::Move { movement, extend });
    let all = WinitKey::Character("a".into());
    let undo = WinitKey::Character("z".into());
    assert_eq!(command(letter.clone(), none), Some(TextCommand::Insert("e".into())));
    assert_eq!(command(all, control), Some(TextCommand::SelectAll));
    assert_eq!(command(undo, control), Some(TextCommand::Undo));
    let named = WinitKey::Named;
    assert_eq!(command(named(WinitNamedKey::Backspace), none), Some(TextCommand::Backspace));
    assert_eq!(command(named(WinitNamedKey::Backspace), control), Some(TextCommand::DeleteWordLeft));
    assert_eq!(command(named(WinitNamedKey::Home), none), step(CaretMove::BufferHome, false));
    assert_eq!(
        command(named(WinitNamedKey::ArrowLeft), held(true, false, false, false)),
        step(CaretMove::GraphemeLeft, true)
    );
}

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
    let space = WinitKey::Character(" ".into());
    assert_eq!(
        content_scroll_key(&space, false),
        Some(SessionScrollKey::PageDown)
    );
    assert_eq!(
        content_scroll_key(&space, true),
        Some(SessionScrollKey::PageUp)
    );
    assert_eq!(
        content_scroll_key(&named(WinitNamedKey::Delete), false),
        None
    );
    assert_eq!(
        content_scroll_key(&WinitKey::Character("i".into()), false),
        None
    );
}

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
    assert!(!is_claimed_ctrl_chord(&WinitKey::Character("l".into())));
    assert!(!is_claimed_ctrl_chord(&WinitKey::Named(
        WinitNamedKey::PageDown
    )));
}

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
        ("h", Trail),
        ("j", Downloads),
        ("u", ViewSource),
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

    let mut rebound = chords.clone();
    rebound.set(Trail, KeyChord::parse_list("ctrl+y").unwrap());
    let h = WinitKey::Character("h".into());
    let y = WinitKey::Character("y".into());
    assert_eq!(run(&rebound, &h, true, false, false), None);
    assert_eq!(run(&rebound, &y, true, false, false), Some(Trail));
    assert_eq!(canvas_shortcut_action(&WinitKey::Character("h".into()), true), None);
    assert_eq!(
        canvas_shortcut_action(&WinitKey::Character("h".into()), false),
        Some(Action::ToggleHeightByDegree)
    );
}
