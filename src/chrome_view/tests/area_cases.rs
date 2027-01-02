use super::*;
use cambium::{Key, KeyEvent, Modifiers, NamedKey};
use genet_scripted_dom::NodeId;

const SIZE: (u32, u32) = (1024, 600);

fn railed_app() -> App {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/first".into()));
    let mut config = app.shell_chrome_config().clone();
    config.layout.activity_rail = true;
    app.set_shell_chrome_config(config);
    app
}

fn shown(app: &App) -> ChromeSurfaces {
    let mut chrome = ChromeSurfaces::new();
    sync(&mut chrome, app);
    chrome
}

fn sync(chrome: &mut ChromeSurfaces, app: &App) {
    chrome.sync(app, &[(0, SIZE.0 as f32, SIZE.1 as f32)]);
    chrome.scene(0, SIZE.0, SIZE.1);
}

fn press(chrome: &mut ChromeSurfaces, key: NamedKey) -> AreaKey {
    chrome.area_key(KeyEvent::new(Key::Named(key)))
}

fn back(chrome: &mut ChromeSurfaces) -> AreaKey {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    chrome.area_key(KeyEvent::with_mods(Key::Named(NamedKey::Tab), shift))
}

fn name(chrome: &ChromeSurfaces) -> String {
    chrome.area_control_name().unwrap_or_default()
}

fn reach(chrome: &mut ChromeSurfaces, wanted: &str) {
    for _ in 0..40 {
        if name(chrome) == wanted {
            return;
        }
        assert_eq!(press(chrome, NamedKey::Tab), AreaKey::Moved);
    }
    panic!("{wanted} is out of the keys' reach");
}

fn walk(chrome: &mut ChromeSurfaces) -> Vec<String> {
    let first = chrome.focused_control();
    let mut names = Vec::new();
    loop {
        names.push(name(chrome));
        press(chrome, NamedKey::Tab);
        if chrome.focused_control() == first {
            return names;
        }
        assert!(names.len() < 40, "the keys never come round: {names:?}");
    }
}

fn read_at(
    chrome: &mut ChromeSurfaces,
    wanted: impl Fn(&ChromeSurfaces, NodeId) -> bool,
) -> NodeId {
    let controls = chrome.accessibility_controls(SIZE.0, SIZE.1);
    let (_, _, node, generation, _) = controls
        .into_iter()
        .find(|control| wanted(chrome, control.2))
        .expect("the control is in the tree");
    for _ in 0..2 {
        let focus = accesskit::Action::Focus;
        chrome
            .accessibility_action(node, generation, focus, SIZE.0, SIZE.1)
            .expect("the focus alone retires nothing");
    }
    node
}

fn ringed(chrome: &mut ChromeSurfaces) -> Option<NodeId> {
    chrome.show_focus(true);
    chrome.scene(0, SIZE.0, SIZE.1);
    chrome.layouts[0].focus_ring()
}

#[test]
fn the_keys_reach_every_button_of_an_area_and_come_round() {
    let app = railed_app();
    let mut chrome = shown(&app);
    assert!(chrome.enter_area(ChromeArea::Toolbar, None));
    let toolbar = walk(&mut chrome);
    for wanted in ["Stop", "Pages in this map", "Page connections", "Panes"] {
        assert!(toolbar.iter().any(|name| name == wanted), "{toolbar:?}");
    }
    assert!(
        !toolbar.iter().any(|name| name.starts_with("Close")),
        "{toolbar:?}"
    );
    assert!(!toolbar.iter().any(|name| name == "Roster"), "{toolbar:?}");

    assert!(chrome.enter_area(ChromeArea::Rail, None));
    assert_eq!(name(&chrome), "Map");
    let rail = walk(&mut chrome);
    for wanted in ["Roster", "Settings", "Fit graph"] {
        assert!(rail.iter().any(|name| name == wanted), "{rail:?}");
    }
    assert_eq!(back(&mut chrome), AreaKey::Moved);
    assert_eq!(Some(&name(&chrome)), rail.last());
    press(&mut chrome, NamedKey::Home);
    assert_eq!(name(&chrome), "Map");
    press(&mut chrome, NamedKey::End);
    assert_eq!(Some(&name(&chrome)), rail.last());

    assert!(
        !chrome.enter_area(ChromeArea::Tiles, None),
        "no tiles are shown"
    );
    assert_eq!(chrome.area(), Some(ChromeArea::Rail));
}

#[test]
fn the_control_with_the_keys_is_ringed_and_a_press_rings_nothing() {
    let app = railed_app();
    let mut chrome = shown(&app);
    assert_eq!(ringed(&mut chrome), None);
    chrome.enter_area(ChromeArea::Rail, None);
    let first = ringed(&mut chrome);
    assert!(first.is_some());
    press(&mut chrome, NamedKey::ArrowDown);
    assert_ne!(ringed(&mut chrome), first);
    chrome.leave_area();
    assert_eq!(ringed(&mut chrome), None);
    let (x, y) = toolbar_point(&chrome, "Panes", SIZE.0, SIZE.1);
    chrome.click(0, x, y, SIZE.0, SIZE.1);
    assert_eq!(ringed(&mut chrome), None);
}

#[test]
fn enter_presses_the_control_and_escape_leaves() {
    let app = railed_app();
    let mut chrome = shown(&app);
    chrome.enter_area(ChromeArea::Rail, None);
    reach(&mut chrome, "Roster");
    let roster = ChromeIntent::Activity(
        crate::panes::kind::ROSTER.into(),
        crate::panes::ActivityPlacement::Base,
    );
    assert_eq!(
        press(&mut chrome, NamedKey::Enter),
        AreaKey::Pressed(vec![roster.clone()])
    );
    assert_eq!(
        press(&mut chrome, NamedKey::Space),
        AreaKey::Pressed(vec![roster])
    );
    assert_eq!(name(&chrome), "Roster");
    assert_eq!(press(&mut chrome, NamedKey::Escape), AreaKey::Left);
}

#[test]
fn a_menu_takes_the_keys_and_gives_them_back_to_its_button() {
    let app = railed_app();
    let mut chrome = shown(&app);
    chrome.enter_area(ChromeArea::Toolbar, None);
    reach(&mut chrome, "Panes");
    let button = chrome.focused_control();
    press(&mut chrome, NamedKey::ArrowDown);
    assert!(chrome.has_menu());
    sync(&mut chrome, &app);
    assert_eq!(ringed(&mut chrome), None, "the menu marks its own row");
    let first = chrome.focused_control();
    assert_ne!(first, button);
    assert_eq!(chrome.menu_row_of(first.unwrap()), Some(0));
    chrome.menu_key("right");
    let second = chrome.focused_control().unwrap();
    assert_eq!(chrome.menu_row_of(second), Some(1));
    chrome.menu_key("home");
    assert_eq!(chrome.focused_control(), first);
    chrome.menu_key("escape");
    assert!(!chrome.has_menu());
    assert_eq!(chrome.focused_control(), button);
    assert_eq!(ringed(&mut chrome), button);

    press(&mut chrome, NamedKey::Enter);
    assert!(chrome.has_menu());
    press(&mut chrome, NamedKey::Tab);
    assert!(!chrome.has_menu(), "Tab closes the menu");
    assert_ne!(chrome.focused_control(), button);
    assert_eq!(chrome.area(), Some(ChromeArea::Toolbar));
}

#[test]
fn a_control_that_goes_away_leaves_the_keys_with_its_neighbour() {
    let mut app = railed_app();
    let member = app.graph_runtimes.focused_member().unwrap();
    let mut chrome = shown(&app);
    chrome.enter_area(ChromeArea::Toolbar, None);
    reach(&mut chrome, "Keep page");
    let at = chrome.area_at;
    let AreaKey::Pressed(intents) = press(&mut chrome, NamedKey::Enter) else {
        panic!("Enter presses the button");
    };
    assert_eq!(intents, [ChromeIntent::KeepNode(member)]);
    app.update(Action::KeepNode { member });
    sync(&mut chrome, &app);
    assert_eq!(chrome.area_at, at);
    assert!(!name(&chrome).is_empty());
    assert!(ringed(&mut chrome).is_some());
}

#[test]
fn a_reader_hears_the_focus_only_while_the_chrome_has_the_keys() {
    let app = railed_app();
    let mut chrome = shown(&app);
    let focused = |chrome: &mut ChromeSurfaces| {
        chrome
            .accessibility_controls(SIZE.0, SIZE.1)
            .into_iter()
            .find(|control| control.4)
            .and_then(|control| control.1.label().map(str::to_owned))
    };
    let (x, y) = toolbar_point(&chrome, "Stop", SIZE.0, SIZE.1);
    chrome.click(0, x, y, SIZE.0, SIZE.1);
    assert_eq!(focused(&mut chrome), None);
    chrome.enter_area(ChromeArea::Rail, None);
    reach(&mut chrome, "Settings");
    assert_eq!(focused(&mut chrome).as_deref(), Some("Settings"));
    chrome.leave_area();
    assert_eq!(focused(&mut chrome), None);

    let (_, _, roster, generation, _) = chrome
        .accessibility_controls(SIZE.0, SIZE.1)
        .into_iter()
        .find(|control| control.1.label() == Some("Roster"))
        .expect("the rail is in the tree");
    let focus = accesskit::Action::Focus;
    let taken = chrome.accessibility_action(roster, generation, focus, SIZE.0, SIZE.1);
    assert_eq!(taken, Some(Vec::new()));
    assert_eq!(chrome.area(), Some(ChromeArea::Rail));
    assert_eq!(name(&chrome), "Roster");
}

#[test]
fn a_reader_moves_in_an_open_menu_and_out_of_it() {
    let app = railed_app();
    let mut chrome = shown(&app);
    chrome.enter_area(ChromeArea::Toolbar, None);
    reach(&mut chrome, "Panes");
    press(&mut chrome, NamedKey::Enter);
    sync(&mut chrome, &app);
    let third = read_at(&mut chrome, |chrome, node| {
        chrome.menu_row_of(node) == Some(2)
    });
    sync(&mut chrome, &app);
    assert_eq!(chrome.focused_control(), Some(third));
    chrome.menu_key("left");
    assert_eq!(
        chrome.menu_row_of(chrome.focused_control().unwrap()),
        Some(1)
    );

    let rail = read_at(&mut chrome, |chrome, node| {
        chrome.area_of(node) == Some(ChromeArea::Rail)
    });
    sync(&mut chrome, &app);
    assert!(!chrome.has_menu(), "the focus went elsewhere");
    assert_eq!(chrome.focused_control(), Some(rail));
    assert_eq!(chrome.area(), Some(ChromeArea::Rail));
}

#[test]
fn rail_reports_the_base_not_secondary_focus_and_commands_are_not_activities() {
    use crate::panes::{ActivityPlacement::*, RailCommand, activity_entries, kind};
    let mut app = railed_app();
    app.update(Action::Activity(kind::INSPECTOR.into(), Beside));
    let peer = app.active_pane.unwrap();
    let mut chrome = shown(&app);
    let entries = activity_entries(&app.project);
    for item in &entries {
        let expected = match item.command {
            RailCommand::Pane(role) => {
                app.update(Action::Activity(role.into(), Base));
                app.reveal_pane(peer);
                sync(&mut chrome, &app);
                let held = chrome.enter_area(ChromeArea::Rail, None);
                assert!(held);
                reach(&mut chrome, item.name);
                let node = chrome.focused_control().unwrap();
                assert_eq!(chrome.activity_control(node), Some(role.into()));
                assert!(
                    chrome.control_says(node, "aria-pressed", "true"),
                    "{}",
                    item.name
                );
                let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
                let buttons = chrome
                    .dom
                    .borrow()
                    .all_with_class(root, "shell-activity-control");
                assert_eq!(
                    buttons
                        .iter()
                        .filter(|&&n| chrome.activity_control(n).is_some()
                            && chrome.control_says(n, "aria-pressed", "true"))
                        .count(),
                    1
                );
                ChromeIntent::Activity(role.into(), Base)
            },
            RailCommand::Search => ChromeIntent::Address,
            RailCommand::Tabs => ChromeIntent::Layout(crate::chrome_layout::ChromeLayout {
                document_rail: !app.shell_chrome_config().layout.document_rail,
                ..app.shell_chrome_config().layout
            }),
            RailCommand::Fit => ChromeIntent::FitGraph,
        };
        assert!(chrome.enter_area(ChromeArea::Rail, None));
        reach(&mut chrome, item.name);
        if !matches!(item.command, RailCommand::Pane(_)) {
            assert!(!chrome.held_activity_menu());
        }
        assert_eq!(
            press(&mut chrome, NamedKey::Enter),
            AreaKey::Pressed(vec![expected]),
            "{}",
            item.name
        );
    }
}

#[test]
fn rail_keyboard_and_accessibility_context_use_the_same_placement_menu() {
    use crate::panes::{ActivityPlacement::*, kind};
    let app = railed_app();
    let mut chrome = shown(&app);
    assert!(chrome.enter_area(ChromeArea::Rail, None));
    reach(&mut chrome, "Roster");
    assert!(chrome.held_activity_menu());
    sync(&mut chrome, &app);
    assert!(chrome.has_menu());
    assert!(chrome.is_in_menu(chrome.focused_control().unwrap()));
    chrome.menu_key("escape");
    sync(&mut chrome, &app);
    assert_eq!(
        chrome.activity_control(chrome.focused_control().unwrap()),
        Some(kind::ROSTER.into())
    );
    assert!(chrome.held_activity_menu());
    sync(&mut chrome, &app);
    assert_eq!(
        chrome.menu_key("enter"),
        Some(vec![ChromeIntent::Activity(kind::ROSTER.into(), Beside)])
    );
    sync(&mut chrome, &app);
    let (_, node, source, generation, _) = chrome
        .accessibility_controls(SIZE.0, SIZE.1)
        .into_iter()
        .find(|(_, _, source, _, _)| chrome.activity_control(*source) == Some(kind::GRAPH.into()))
        .unwrap();
    assert!(node.supports_action(accesskit::Action::ShowContextMenu));
    assert!(chrome.routes_accessibility_action(source, accesskit::Action::ShowContextMenu));
    assert!(!chrome.routes_accessibility_action(source, accesskit::Action::SetValue));
    let (_, _, ordinary, _, _) = chrome
        .accessibility_controls(SIZE.0, SIZE.1)
        .into_iter()
        .find(|(_, node, source, _, _)| {
            !node.is_disabled() && chrome.activity_control(*source).is_none()
        })
        .unwrap();
    assert!(!chrome.routes_accessibility_action(ordinary, accesskit::Action::ShowContextMenu));
    assert!(
        chrome
            .accessibility_action(
                source,
                generation.wrapping_add(1),
                accesskit::Action::ShowContextMenu,
                SIZE.0,
                SIZE.1,
            )
            .is_none()
    );
    chrome
        .accessibility_action(
            source,
            generation,
            accesskit::Action::ShowContextMenu,
            SIZE.0,
            SIZE.1,
        )
        .unwrap();
    sync(&mut chrome, &app);
    assert!(
        chrome
            .accessibility_controls(SIZE.0, SIZE.1)
            .iter()
            .any(|(_, n, _, _, _)| n.label() == Some("Open in new window"))
    );
    chrome.menu_key("down");
    assert_eq!(
        chrome.menu_key("enter"),
        Some(vec![ChromeIntent::Activity(kind::GRAPH.into(), Window)])
    );
    assert!(!chrome.has_menu());
}

#[test]
fn back_menu_keyboard_context_accessibility_hold_short_press_and_cancel() {
    check_history_menu(HistoryDirection::Back);
}

#[test]
fn forward_menu_keyboard_context_accessibility_hold_short_press_and_cancel() {
    check_history_menu(HistoryDirection::Forward);
}

fn check_history_menu(direction: HistoryDirection) {
    let mut app = railed_app();
    let first = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(first));
    app.graph_runtimes.visit("https://example.test/second");
    app.update(Action::ReadGraphMember(
        app.graph_runtimes.focused_member().unwrap(),
    ));
    if direction.forward() {
        app.update(Action::NavBack);
    }
    let mut chrome = shown(&app);
    let node = chrome.history_control(direction).unwrap();
    let (_, button, _, generation, _) = chrome
        .accessibility_controls(SIZE.0, SIZE.1)
        .into_iter()
        .find(|(_, _, source, _, _)| *source == node)
        .unwrap();
    let context = accesskit::Action::ShowContextMenu;
    assert!(button.supports_action(context));
    assert!(
        chrome
            .accessibility_action(node, generation, context, SIZE.0, SIZE.1)
            .is_some()
    );
    sync(&mut chrome, &app);
    assert!(chrome.history_menu_shown());
    assert_eq!(
        chrome.runner.state().menu,
        Some(ChromeMenu::History(direction))
    );
    assert!(chrome.is_in_menu(chrome.focused_control().unwrap()));
    chrome.menu_key("escape");
    sync(&mut chrome, &app);
    assert!(chrome.held_history_menu());
    sync(&mut chrome, &app);
    assert_eq!(
        chrome.menu_key("enter"),
        Some(vec![ChromeIntent::HistoryTo(
            app.history_stops(direction)[0].clone()
        )])
    );
    sync(&mut chrome, &app);
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    let (l, t, w, h) = chrome.layouts[0]
        .placed_rect(
            &chrome.dom.borrow(),
            root,
            chrome.history_control(direction).unwrap(),
        )
        .unwrap();
    let (x, y) = (l + w / 2., t + h / 2.);
    chrome.start_history(direction, None, x, y);
    chrome.move_history(None, x + 100., y);
    assert_eq!(
        chrome.release_history(None, x, y),
        Some(ChromeIntent::MenuChanged)
    );
    chrome.start_history(direction, None, x, y);
    assert_eq!(
        chrome.release_history(None, x, y),
        Some(ChromeIntent::Scope(
            crate::scope_navigation::ScopeCommand::Navigate(direction.scope())
        ))
    );
    chrome.start_history(direction, Some(1), x, y);
    let deadline = chrome.history_deadline().unwrap();
    assert!(!chrome.poll_history(deadline - std::time::Duration::from_millis(1)));
    assert!(chrome.poll_history(deadline));
    assert_eq!(chrome.release_history(Some(2), x, y), None);
    assert_eq!(
        chrome.release_history(Some(1), x, y),
        Some(ChromeIntent::MenuChanged)
    );
    sync(&mut chrome, &app);
    assert!(chrome.history_menu_shown());
}
