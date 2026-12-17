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

#[test]
fn resizing_across_address_collapse_keeps_one_editor_and_the_warning() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("http://example.test/plain".into()));
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarChar('a'));
    // Equal usable widths on platforms with left or right native controls.
    if cfg!(target_os = "macos") {
        let mut config = app.shell_chrome_config().clone();
        config.titlebar_insets.insert(0, cambium_rootstock::TitlebarInsets {
            left: 108., right: 0., height: 40.,
        });
        app.set_shell_chrome_config(config);
    }
    let mut chrome = ChromeSurfaces::new();
    let mut previous = None;
    for width in [1024, 320, 420, 1024] {
        chrome.sync(&app, &[(0, width as f32, 600.0)]);
        let _ = chrome.scene(0, width, 600);
        let state = chrome.runner.state();
        let edit = (state.omnibar_input.clone(), state.omnibar_selection.clone());
        if let Some(old) = previous.replace(edit.clone()) {
            assert_eq!(old, edit);
        }
        if width == 320 {
            assert!(!state.inline_address);
            let field = node_with(&chrome, "data-key", crate::a11y::OMNIBAR_KEY).unwrap();
            let card = node_with(&chrome, "class", "omni").unwrap();
            assert!(card.2 >= 300. && card.0 + card.2 <= 320. && field.2 > 200., "{card:?}, {field:?}");
            let warning = node_with(&chrome, "class", "address-trust-warn").unwrap();
            assert!(warning.2 > 0. && warning.0 + warning.2 <= width as f32);
        } else {
            assert!(state.inline_address);
        }
    }
}

#[test]
fn narrow_controls_fit_between_the_compass_and_captions_at_zoom() {
    for (width, zoom) in [(320, 1.0), (320, 1.5), (420, 1.0), (720, 1.25), (1100, 1.0)] {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("http://example.test/plain".into()));
        let mut config = app.shell_chrome_config().clone();
        config.appearance.ui_zoom = zoom;
        app.set_shell_chrome_config(config);
        let mut chrome = ChromeSurfaces::new();
        chrome.sync(&app, &[(0, width as f32, 600.)]);
        let _ = chrome.scene(0, width, 600);
        let compass = node_with(&chrome, "class", "cambium-scope-controls").unwrap();
        let field = node_with(&chrome, "class", "cambium-scope-location").unwrap();
        let more = node_with(&chrome, "aria-label", "Panes").unwrap();
        let end = width as f32 - window_title_bar::caption_width();
        assert!(compass.0 + compass.2 <= field.0 && field.0 + field.2 <= more.0
            && more.0 + more.2 <= end && field.2 >= 32.,
            "{width} at {zoom}: {compass:?} {field:?} {more:?}, end {end}");
        if let Some(min) = node_with(&chrome, "data-window-action", "minimize") {
            let last = node_with(&chrome, "data-action", "open-mere-panel").unwrap_or(more);
            assert!(last.0 + last.2 <= min.0, "{width}: {last:?} overlaps {min:?}");
        }
        if width == 420 {
            assert!(field.2 >= 132., "{field:?}");
        }
    }
}

#[test]
fn a_bottom_toolbar_opens_suggestions_inward() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://alpha".into()));
    let mut config = app.shell_chrome_config().clone();
    config.layout.toolbar_bottom = true;
    app.set_shell_chrome_config(config);
    app.update(Action::OmnibarOpen { command: false });
    app.update(Action::OmnibarChar('a'));
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 420., 500.)]);
    let _ = chrome.scene(0, 420, 500);
    let field = node_with(&chrome, INLINE_ADDRESS_ATTR, "true").unwrap();
    let card = node_with(&chrome, "class", "omni").unwrap();
    assert!(field.1 > 450. && card.1 > 0. && card.1 + card.3 <= field.1, "{field:?} {card:?}");
}

#[test]
#[cfg(not(target_os = "macos"))]
fn caption_buttons_keep_the_toolbar_box_centre_line_and_pitch() {
    for zoom in [1.0, 1.5] {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("http://example.test/plain".into()));
        let mut config = app.shell_chrome_config().clone();
        config.appearance.ui_zoom = zoom;
        app.set_shell_chrome_config(config);
        let mut chrome = ChromeSurfaces::new();
        chrome.sync(&app, &[(0, 1100., 600.)]);
        let _ = chrome.scene(0, 1100, 600);
        let command = node_with(&chrome, "aria-label", "Panes").unwrap();
        let captions = ["minimize", "maximize", "close"]
            .map(|action| node_with(&chrome, "data-window-action", action).unwrap());
        for caption in captions {
            assert_eq!((caption.2, caption.3), (command.2, command.3), "{zoom}: {caption:?}");
            let (a, b) = (caption.1 + caption.3 / 2.0, command.1 + command.3 / 2.0);
            assert!((a - b).abs() < 0.6, "{zoom}: caption centre {a}, command centre {b}");
        }
        for pair in captions.windows(2) {
            assert!((pair[1].0 - pair[0].0 - 32.0).abs() < 0.1, "{zoom}: {captions:?}");
        }
    }
}

#[test]
#[cfg(not(target_os = "macos"))]
fn the_panes_menu_sets_the_window_button_icon_size_inside_the_same_boxes() {
    use crate::chrome_layout::WindowButtonIcons;
    let mut app = App::test_stub();
    let mut chrome = ChromeSurfaces::new();
    let size = (1100_u32, 900_u32);
    let mut boxes = Vec::new();
    for icons in WindowButtonIcons::ALL {
        chrome.sync(&app, &[(0, size.0 as f32, size.1 as f32)]);
        let (x, y) = toolbar_point(&chrome, "Panes", size.0, size.1);
        chrome.click(0, x, y, size.0, size.1);
        let (x, y) = toolbar_point(&chrome, icons.label(), size.0, size.1);
        let intents = chrome.click(0, x, y, size.0, size.1);
        let [ChromeIntent::Layout(layout)] = intents.as_slice() else {
            panic!("{}: {intents:?}", icons.label());
        };
        assert_eq!(layout.window_button_icons, icons);
        app.update(Action::SetChromeLayout(*layout));
        chrome.sync(&app, &[(0, size.0 as f32, size.1 as f32)]);
        let _ = chrome.scene(0, size.0, size.1);
        let mark = node_with(&chrome, "class", "window-caption-mark window-caption-maximize").unwrap();
        assert_eq!((mark.2, mark.3), (icons.px(), icons.px()));
        boxes.push(node_with(&chrome, "data-window-action", "maximize").unwrap());
    }
    assert!(boxes.windows(2).all(|pair| pair[0] == pair[1]), "{boxes:?}");
}
