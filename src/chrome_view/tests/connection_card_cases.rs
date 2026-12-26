use super::*;
use crate::connection_answer::{
    Command,
    tests::{Asked, joined_pages},
};
use graphshell_host::connection_answer::ConnectionCommand;

const SIZE: (u32, u32) = (1280, 760);

fn sync(chrome: &mut ChromeSurfaces, asked: &Asked) {
    chrome.sync(&asked.app, &[(0, SIZE.0 as f32, SIZE.1 as f32)]);
    let _ = toolbar_point(chrome, "Panes", SIZE.0, SIZE.1);
}

fn named(key: cambium::NamedKey) -> cambium::KeyEvent {
    cambium::KeyEvent::new(cambium::Key::Named(key))
}

/// Carries one key's commands to the app, as the shell does.
fn key(chrome: &mut ChromeSurfaces, asked: &mut Asked, key: cambium::NamedKey) {
    for intent in chrome.connection_key(named(key)) {
        match intent {
            ChromeIntent::Connection(command) => {
                asked.app.update(Action::ShowConnection(command));
            },
            other => panic!("{other:?}"),
        }
    }
    sync(chrome, asked);
}

fn focused_label(chrome: &ChromeSurfaces) -> String {
    let node = chrome.runner.focus(chrome.projections[0]).expect("a focus");
    let space = layout_dom_api::Namespace::from("");
    let label = layout_dom_api::LocalName::from("aria-label");
    let dom = chrome.dom.borrow();
    dom.attribute(node, &space, &label)
        .unwrap_or_default()
        .to_string()
}

#[test]
fn the_answer_can_be_read_and_closed_by_keyboard_alone() {
    use cambium::NamedKey::{ArrowDown, Enter, Tab};
    let mut asked = joined_pages();
    let mut chrome = ChromeSurfaces::new();
    sync(&mut chrome, &asked);
    assert!(!chrome.connection_has_keys());

    chrome
        .runner
        .update(|state| state.menu = Some(ChromeMenu::Connections));
    sync(&mut chrome, &asked);
    let (x, y) = toolbar_point(&chrome, crate::connection_answer::ASK, SIZE.0, SIZE.1);
    let intents = chrome.click(0, x, y, SIZE.0, SIZE.1);
    let [ChromeIntent::Connection(choose @ Command::Choose { .. })] = intents[..] else {
        panic!("{intents:?}");
    };
    asked.app.update(Action::ShowConnection(choose));
    sync(&mut chrome, &asked);
    assert!(chrome.connection_has_keys(), "the question takes the keys");
    assert_eq!(ringed(&mut chrome), chrome.runner.focus(chrome.projections[0]));
    for _ in 0..12 {
        key(&mut chrome, &mut asked, Tab);
        if focused_label(&chrome).contains("tide-tables") {
            break;
        }
    }
    key(&mut chrome, &mut asked, Enter);
    assert!(
        focused_label(&chrome).starts_with("By way of"),
        "{}",
        focused_label(&chrome)
    );
    let first = focused_label(&chrome);
    key(&mut chrome, &mut asked, ArrowDown);
    assert_ne!(focused_label(&chrome), first);
    for _ in 0..12 {
        key(&mut chrome, &mut asked, Tab);
        if focused_label(&chrome).contains("harbour-log") {
            break;
        }
    }
    key(&mut chrome, &mut asked, Enter);
    let peek = asked.app.reading.cards.peek.clone().expect("Enter peeks");
    assert_eq!(peek.member, Some(asked.pages[2]));
    asked.press(ConnectionCommand::Done);
    sync(&mut chrome, &asked);
    assert!(!chrome.connection_has_keys());
}

/// The control the painted chrome rings.
fn ringed(chrome: &mut ChromeSurfaces) -> Option<genet_scripted_dom::NodeId> {
    chrome.show_focus(true);
    chrome.scene(0, SIZE.0, SIZE.1);
    chrome.layouts[0].focus_ring()
}

#[test]
fn a_press_outside_the_card_gives_the_keys_back() {
    let mut asked = joined_pages();
    asked.ask();
    let mut chrome = ChromeSurfaces::new();
    sync(&mut chrome, &asked);
    assert!(chrome.connection_has_keys());
    chrome.click(0, 300.0, 400.0, SIZE.0, SIZE.1);
    assert!(!chrome.connection_has_keys());
    assert_eq!(ringed(&mut chrome), None);
    let (x, y) = toolbar_point(&chrome, "Swap ends", SIZE.0, SIZE.1);
    let swap = Command::Card(ConnectionCommand::Swap);
    assert_eq!(
        chrome.click(0, x, y, SIZE.0, SIZE.1),
        [ChromeIntent::Connection(swap)]
    );
    assert!(chrome.connection_has_keys());
    assert_eq!(ringed(&mut chrome), None, "a press shows no ring");
    key(&mut chrome, &mut asked, cambium::NamedKey::Tab);
    assert!(ringed(&mut chrome).is_some(), "the next key does");
}
