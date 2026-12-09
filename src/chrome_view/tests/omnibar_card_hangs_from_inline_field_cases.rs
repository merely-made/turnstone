// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn node_with(chrome: &ChromeSurfaces, name: &str, value: &str) -> Option<(f32, f32, f32, f32)> {
    let root = chrome.runner.window_root(chrome.projections[0])?;
    let dom = chrome.dom.borrow();
    let namespace = layout_dom_api::Namespace::default();
    let key = name.into();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if dom.attribute(node, &namespace, &key) == Some(value) {
            return chrome.layouts[0].node_rect(&dom, root, node);
        }
        pending.extend(dom.dom_children(node));
    }
    None
}

#[test]
fn the_address_lines_suggestions_hang_from_the_inline_field() {
    for width in [1180.0_f32, 720.0] {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("mere://alpha".to_string()));
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarChar('a'));
        let mut chrome = ChromeSurfaces::new();
        chrome.sync(&app, &[(0, width, 600.0)]);
        assert!(chrome.runner.state().inline_address, "the line edits in the bar");
        assert!(!chrome.runner.state().rows.is_empty(), "typing offers rows");
        let _ = chrome.scene(0, width as u32, 600);
        let field = node_with(&chrome, INLINE_ADDRESS_ATTR, "true").expect("inline field laid out");
        let card = node_with(&chrome, "class", "omni").expect("suggestion card laid out");
        if width >= field.0 + card.2 + 8.0 {
            assert!(
                (card.0 - field.0).abs() < 1.0,
                "at {width} wide the card's left {} meets the field's left {}",
                card.0,
                field.0
            );
        } else {
            // Too narrow to hang from the field: pulled left, inside the window.
            assert!(card.0 < field.0 && card.0 + card.2 <= width, "{card:?} at {width}");
        }
        assert!(card.1 >= field.1 + field.3, "the card opens below the field");
        assert!(card.2 + 0.5 >= field.2, "the card {card:?} spans the field {field:?}");
    }
}

#[test]
fn the_ime_caret_is_read_from_the_field_that_edits() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://alpha".to_string()));
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarChar('a'));
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1180.0, 600.0)]);
    let _ = chrome.scene(0, 1180, 600);
    let field = node_with(&chrome, INLINE_ADDRESS_ATTR, "true").expect("inline field laid out");
    let caret = chrome.omnibar_caret_rect().expect("caret laid out");
    assert!(
        caret.0 >= field.0 && caret.0 <= field.0 + field.2 && caret.1 >= field.1 && caret.1 < field.1 + field.3,
        "caret {caret:?} sits in the bar's field {field:?}"
    );

    app.update(Action::OmnibarClose);
    app.update(Action::OmnibarOpen { command: true });
    chrome.sync(&app, &[(0, 1180.0, 600.0)]);
    let _ = chrome.scene(0, 1180, 600);
    let input = node_with(&chrome, "data-key", crate::a11y::OMNIBAR_KEY).expect("card input");
    let caret = chrome.omnibar_caret_rect().expect("card caret laid out");
    assert!(caret.1 >= input.1 && caret.1 < input.1 + input.3, "caret {caret:?} in card input {input:?}");
}
