use super::*;
use crate::{action::Action, controls::*};
use std::time::{Duration, Instant};
fn fixture() -> (App, ChromeSurfaces) {
    let mut app = App::test_stub();
    app.personal = crate::controls::personal::Personal::default();
    let group = Group {
        id: key(),
        name: "Tools".into(),
        division: Division::Wedges,
        style: Style {
            shape: Shape::Circle,
            height: 32,
            ..Default::default()
        },
        members: [
            ("Fit", "view:fit"),
            ("Reload", "nav:reload"),
            ("Back history", "nav:back-history"),
        ]
        .into_iter()
        .map(|(label, id)| Face {
            key: key(),
            label: label.into(),
            icon: label[..1].into(),
            binding: Binding {
                command: id.into(),
                hold: "nav:forward-history".into(),
                secondary: "nav:back-history".into(),
                wheel_up: "view:fit".into(),
                ..Default::default()
            },
        })
        .collect(),
    };
    app.personal
        .change(|l| {
            l.toolbar.push(Placement::new(&group.id));
            l.definitions.insert(group.id.clone(), group);
        })
        .unwrap();
    let mut chrome = ChromeSurfaces::new();
    sync(&mut chrome, &app, 1280);
    (app, chrome)
}
fn sync(c: &mut ChromeSurfaces, a: &App, w: u32) {
    c.sync(a, &[(0, w as f32, 720.)]);
    c.scene(0, w, 720);
}
fn rect(c: &ChromeSurfaces) -> (f32, f32, f32, f32) {
    let root = c.runner.window_root(c.projections[0]).unwrap();
    let dom = c.dom.borrow();
    let node = dom.all_with_class(root, "personal-control")[0];
    c.layouts[0].placed_rect(&dom, root, node).unwrap()
}
#[test]
fn presented_wedges_target_the_visible_member_hold_cancels_click_and_resize_cancels_hold() {
    let (app, mut c) = fixture();
    let (l, t, w, h) = rect(&c);
    assert!(w > 20. && h > 20., "{l} {t} {w} {h}");
    let center = |i| {
        let (x, y) = Division::Wedges.center(i, 3, w, h);
        (l + x, t + y)
    };
    for (i, id) in ["view:fit", "nav:reload", "nav:back-history"]
        .into_iter()
        .enumerate()
    {
        let (x, y) = center(i);
        assert_eq!(
            c.click(0, x, y, 1280, 720),
            [ChromeIntent::Named(id.into())]
        );
    }
    assert!(c.click(0, l + 0.1, t + 0.1, 1280, 720).is_empty());
    let (x, y) = center(0);
    assert_eq!(
        c.start_button(None, x, y, true),
        Some(ChromeIntent::Named("nav:back-history".into()))
    );
    assert_eq!(c.wheel_command(x, y, true).as_deref(), Some("view:fit"));
    c.start_button(Some(7), x, y, false).unwrap();
    assert!(c.poll_history(Instant::now() + Duration::from_secs(1)));
    assert_eq!(
        c.take_held_command().as_deref(),
        Some("nav:forward-history")
    );
    assert_eq!(
        c.release_history(Some(7), x, y),
        Some(ChromeIntent::MenuChanged)
    );
    c.start_button(None, x, y, false).unwrap();
    let (u, v) = center(1);
    c.move_history(None, u, v);
    assert_eq!(
        c.release_history(None, x, y),
        Some(ChromeIntent::MenuChanged)
    );
    c.start_button(None, x, y, false).unwrap();
    sync(&mut c, &app, 224);
    assert!(!c.poll_history(Instant::now() + Duration::from_secs(1)));
    assert_eq!(
        c.release_history(None, x, y),
        Some(ChromeIntent::MenuChanged)
    );
    let state = c.runner.state();
    assert_eq!(toolbar::Row::new(state, &state.windows[0]).personal, 0);
    assert!(super::personal::menu(state, 0).len() >= 3);
    sync(&mut c, &app, 1280);
    let controls = c.accessibility_controls(1280, 720);
    let (_, _, node, generation, _) = controls
        .iter()
        .find(|(_, n, node, _, _)| {
            n.label() == Some("Reload") && c.control_says(*node, "data-member", "1")
        })
        .unwrap();
    assert_eq!(
        c.accessibility_action(*node, *generation, accesskit::Action::Click, 1280, 720),
        Some(vec![ChromeIntent::Named("nav:reload".into())])
    );
}
#[test]
fn menu_commands_survive_custom_gestures() {
    use crate::panes::named::history::menu::Direction;
    let mut app = App::test_stub();
    app.personal = crate::controls::personal::Personal::default();
    app.update(Action::OpenAddress("https://example.test/one".into()));
    app.update(Action::ReadGraphMember(
        app.graph_runtimes.focused_member().unwrap(),
    ));
    app.graph_runtimes.visit("https://example.test/two");
    app.update(Action::ReadGraphMember(
        app.graph_runtimes.focused_member().unwrap(),
    ));
    app.personal
        .change(|l| {
            let b = Binding {
                secondary: "view:fit".into(),
                hold: "view:fit".into(),
                ..Default::default()
            };
            l.compass = Compass {
                style: Some(Style {
                    shape: Shape::Capsule,
                    ..Default::default()
                }),
                back: b.clone(),
                forward: b,
                ..Default::default()
            };
        })
        .unwrap();
    let mut chrome = ChromeSurfaces::new();
    for d in Direction::BOTH {
        if d.forward() {
            app.update(Action::NavBack);
        }
        sync(&mut chrome, &app, 1280);
        let (l, t, w, h) = rect(&chrome);
        let (x, y) = (l + w * if d.forward() { 0.75 } else { 0.25 }, t + h / 2.);
        assert_eq!(chrome.history_at(x, y), Some(d));
        assert_eq!(chrome.history_secondary(d).as_deref(), Some("view:fit"));
        chrome.start_history(d, None, x, y);
        assert!(chrome.poll_history(Instant::now() + Duration::from_secs(1)));
        assert_eq!(chrome.take_held_command().as_deref(), Some("view:fit"));
        assert_eq!(
            chrome.release_history(None, x, y),
            Some(ChromeIntent::MenuChanged)
        );
        let before = app.history_stops(d);
        assert!(!before.is_empty());
        let id = if d.forward() {
            "nav:forward-history"
        } else {
            "nav:back-history"
        };
        app.update(app.surface_action(id).unwrap());
        sync(&mut chrome, &app, 330);
        assert_eq!(chrome.runner.state().history_rows, before);
        chrome.dismiss_menu();
        assert_eq!(app.history_stops(d), before);
    }
}

#[cfg(feature = "authoring")]
#[test]
fn notebook_click_and_shortcut_use_the_pin_and_hold_selects_once() {
    let mut app = App::test_stub();
    app.personal = crate::controls::personal::Personal::default();
    app.update(Action::OpenAddress("https://example.test/clip".into()));
    app.update(Action::ReadGraphMember(
        app.graph_runtimes.focused_member().unwrap(),
    ));
    let pin = "knot:clip-to-notebook";
    let choose = "knot:choose-clip-destination";
    let shortcut = "Ctrl+Alt+J";
    let group = Group {
        id: key(),
        name: "Clip".into(),
        members: vec![Face {
            key: key(),
            label: "Clip".into(),
            binding: Binding {
                command: pin.into(),
                hold: choose.into(),
                shortcut: shortcut.into(),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    app.personal
        .change(|l| {
            l.toolbar.push(Placement::new(&group.id));
            l.definitions.insert(group.id.clone(), group);
        })
        .unwrap();
    let mut chrome = ChromeSurfaces::new();
    sync(&mut chrome, &app, 1280);
    let (l, t, w, h) = rect(&chrome);
    let (x, y) = (l + w / 2., t + h / 2.);
    let chord = crate::shell_services::KeyChord::parse(shortcut).unwrap();
    assert_eq!(app.personal.shortcut(chord).as_deref(), Some(pin));
    chrome.start_button(None, x, y, false).unwrap();
    assert_eq!(
        chrome.release_history(None, x, y),
        Some(ChromeIntent::Named(pin.into()))
    );
    assert!(matches!(
        app.surface_action(pin),
        Some(Action::ClipToNotebook { choose: false })
    ));
    chrome.start_button(None, x, y, false).unwrap();
    assert!(chrome.poll_history(Instant::now() + Duration::from_secs(1)));
    assert_eq!(chrome.take_held_command().as_deref(), Some(choose));
    assert!(matches!(
        app.surface_action(choose),
        Some(Action::ClipToNotebook { choose: true })
    ));
    assert_eq!(
        chrome.release_history(None, x, y),
        Some(ChromeIntent::MenuChanged)
    );
    assert!(chrome.take_held_command().is_none());
}

#[test]
fn physical_coordinates_at_double_scale_select_and_hold_the_painted_region() {
    let (mut app, mut c) = fixture();
    let mut config = app.shell_chrome_config().clone();
    config.layout_scales.insert(0, 2.0);
    app.set_shell_chrome_config(config);
    c.sync(&app, &[(0, 2560., 1440.)]);
    c.scene(0, 2560, 1440);
    let (l, t, w, h) = rect(&c);
    let (dx, dy) = Division::Wedges.center(0, 3, w, h);
    let (x, y) = ((l + dx) * 2., (t + dy) * 2.);
    assert!(c.start_button(None, x / 2., y / 2., false).is_none());
    assert_eq!(
        c.click(0, x, y, 2560, 1440),
        [ChromeIntent::Named("view:fit".into())]
    );
    assert_eq!(c.wheel_command(x, y, true).as_deref(), Some("view:fit"));
    c.start_button(None, x, y, false).unwrap();
    assert!(c.poll_history(Instant::now() + Duration::from_secs(1)));
    assert_eq!(
        c.take_held_command().as_deref(),
        Some("nav:forward-history")
    );
    assert_eq!(
        c.release_history(None, x, y),
        Some(ChromeIntent::MenuChanged)
    );
}
