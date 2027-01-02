use super::*;
use genet_scripted_dom::NodeId;

fn attribute(chrome: &ChromeSurfaces, node: NodeId, name: &str) -> Option<String> {
    chrome
        .dom
        .borrow()
        .attribute(
            node,
            &layout_dom_api::Namespace::from(""),
            &layout_dom_api::LocalName::from(name),
        )
        .map(str::to_owned)
}

fn named(chrome: &ChromeSurfaces, parent: NodeId, class: &str) -> Vec<NodeId> {
    chrome.dom.borrow().all_with_class(parent, class)
}

fn menu(chrome: &ChromeSurfaces) -> NodeId {
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    named(chrome, root, "chrome-menu")[0]
}

fn enabled(chrome: &ChromeSurfaces) -> Vec<NodeId> {
    named(chrome, menu(chrome), "shell-control")
        .into_iter()
        .filter(|node| attribute(chrome, *node, "aria-disabled").as_deref() != Some("true"))
        .collect()
}

fn highlighted(chrome: &ChromeSurfaces) -> NodeId {
    let rows: Vec<_> = named(chrome, menu(chrome), "chrome-menu-entry")
        .into_iter()
        .filter(|row| attribute(chrome, *row, "data-menu-focus").as_deref() == Some("true"))
        .collect();
    assert_eq!(rows.len(), 1, "one row is highlighted");
    let control = named(chrome, rows[0], "shell-control")[0];
    assert!(enabled(chrome).contains(&control), "the highlight is on a control that acts");
    control
}

pub(super) fn focus_panes_row(chrome: &mut ChromeSurfaces, label: &str) {
    chrome.menu_key("home").unwrap();
    let selected = |chrome: &ChromeSurfaces| attribute(chrome, highlighted(chrome), "aria-label");
    assert_eq!(selected(chrome).as_deref(), Some("Personal panes…"));
    for _ in 0..enabled(chrome).len() {
        if selected(chrome).as_deref() == Some(label) {
            return;
        }
        assert!(chrome.menu_key("right").unwrap().is_empty());
    }
    panic!("missing Panes row: {label}");
}

fn assert_shown(chrome: &ChromeSurfaces, control: NodeId) {
    let dom = chrome.dom.borrow();
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    let shown = chrome.layouts[0]
        .node_rect(&dom, root, control)
        .expect("the highlighted control is scrolled out");
    let full = (22.0 + 6.0 * chrome.runner.state().zoom).floor();
    assert!(shown.3 >= full - 0.1, "only {} of {full} shows", shown.3);
}

fn open_panes(app: &App, width: u32, height: u32) -> ChromeSurfaces {
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(app, &[(0, width as f32, height as f32)]);
    let (x, y) = toolbar_point(&chrome, "Panes", width, height);
    chrome.click(0, x, y, width, height);
    chrome.scene(0, width, height);
    chrome
}

#[test]
fn the_compact_menus_highlight_enter_and_scroll_share_one_selection() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/".into()));
    for width in [320, 420] {
        let mut chrome = open_panes(&app, width, 360);
        let controls = enabled(&chrome);
        let all = named(&chrome, menu(&chrome), "shell-control");
        let gap = all
            .iter()
            .position(|node| !controls.contains(node))
            .expect("a disabled row sits among the others");
        assert!(gap + 1 < all.len());
        for (step, control) in controls.iter().enumerate() {
            assert_eq!(highlighted(&chrome), *control, "{width}: step {step}");
            assert_shown(&chrome, *control);
            chrome.menu_key("right");
            chrome.sync(&app, &[(0, width as f32, 360.0)]);
            chrome.scene(0, width, 360);
        }
        assert_eq!(highlighted(&chrome), controls[0], "right from the last row wraps");
        assert_shown(&chrome, controls[0]);
        chrome.menu_key("left");
        chrome.scene(0, width, 360);
        assert_eq!(highlighted(&chrome), *controls.last().unwrap());
        assert_shown(&chrome, *controls.last().unwrap());

        let after_gap = controls
            .iter()
            .position(|node| all.iter().position(|other| other == node) > Some(gap))
            .unwrap();
        for steps in [0, after_gap, controls.len() - 1] {
            let mut chrome = open_panes(&app, width, 360);
            for _ in 0..steps {
                chrome.menu_key("right");
            }
            let control = highlighted(&chrome);
            let label = attribute(&chrome, control, "aria-label");
            let mut pointer = open_panes(&app, width, 360);
            let same = enabled(&pointer)
                .into_iter()
                .find(|node| attribute(&pointer, *node, "aria-label") == label)
                .unwrap();
            let projection = pointer.projections[0];
            let clicked =
                pointer
                    .runner
                    .dispatch_click(projection, same, PointerClick::at((0.0, 0.0)));
            assert_eq!(chrome.menu_key("enter").unwrap(), clicked, "{width}: {label:?}");
        }
    }
}

#[test]
fn up_and_down_stay_in_one_column_of_the_panes_menu() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/".into()));
    let mut chrome = open_panes(&app, 420, 360);
    let left = |chrome: &ChromeSurfaces, node: NodeId| {
        let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
        let rect = chrome.layouts[0].placed_rect(&chrome.dom.borrow(), root, node);
        rect.expect("every row has its place").0
    };
    let controls = enabled(&chrome);
    let (first, other): (Vec<_>, Vec<_>) = controls
        .iter()
        .copied()
        .partition(|node| (left(&chrome, *node) - left(&chrome, controls[0])).abs() < 1.0);
    assert!(first.len() > 2 && other.len() > 2);
    for control in &first {
        assert_eq!(highlighted(&chrome), *control);
        assert_shown(&chrome, *control);
        chrome.menu_key("down");
        chrome.scene(0, 420, 360);
    }
    assert_eq!(highlighted(&chrome), first[0], "down from the last row wraps");
    chrome.menu_key("up");
    assert_eq!(highlighted(&chrome), *first.last().unwrap());
    chrome.menu_key("home");
    chrome.menu_key("right");
    assert_eq!(highlighted(&chrome), other[0]);
    chrome.menu_key("down");
    assert_eq!(highlighted(&chrome), other[1]);
}

#[test]
fn a_menu_that_opens_on_a_disabled_row_highlights_the_first_that_acts() {
    let app = App::test_stub();
    let mut chrome = open_panes(&app, 420, 360);
    let pages = enabled(&chrome)
        .into_iter()
        .find(|node| {
            attribute(&chrome, *node, "aria-label").as_deref() == Some("Pages in this map")
        })
        .unwrap();
    while highlighted(&chrome) != pages {
        chrome.menu_key("right");
    }
    assert_eq!(chrome.menu_key("enter").unwrap(), [ChromeIntent::MenuChanged]);
    assert_eq!(chrome.runner.state().menu, Some(ChromeMenu::Documents));
    for control in enabled(&chrome) {
        assert_eq!(highlighted(&chrome), control);
        chrome.menu_key("down");
    }
}

#[test]
fn escape_from_a_nested_menu_returns_focus_to_the_toolbar_control() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/".into()));
    let mut chrome = open_panes(&app, 360, 600);
    let projection = chrome.projections[0];
    let opener = chrome.menu_opener.unwrap();
    assert_eq!(attribute(&chrome, opener, "aria-label").as_deref(), Some("Panes"));
    assert_eq!(chrome.runner.focus(projection), Some(highlighted(&chrome)));
    let (x, y) = toolbar_point(&chrome, "Connection report", 360, 600);
    chrome.click(0, x, y, 360, 600);
    chrome.sync(&app, &[(0, 360.0, 600.0)]);
    assert_eq!(chrome.runner.state().menu, Some(ChromeMenu::ConnectionReport));
    let first = highlighted(&chrome);
    assert_eq!(
        attribute(&chrome, first, "aria-label").as_deref(),
        Some("Site settings for https://example.test")
    );
    chrome.menu_key("escape");
    assert!(!chrome.has_menu());
    assert_eq!(chrome.runner.focus(projection), Some(opener));
}
