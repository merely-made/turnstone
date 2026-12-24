use super::*;

const W: u32 = 1024;
const H: u32 = 600;

fn toolbar() -> ChromeSurfaces {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://alpha".into()));
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, W as f32, H as f32)]);
    chrome.scene(0, W, H);
    chrome
}

fn names_shown(chrome: &mut ChromeSurfaces) -> usize {
    chrome.scene(0, W, H);
    let dom = chrome.dom.borrow();
    let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
    dom.all_with_class(root, "action-hint")
        .into_iter()
        .filter(|name| chrome.layouts[0].node_rect(&dom, root, *name).is_some())
        .count()
}

#[test]
fn a_toolbar_button_shows_its_name_under_the_pointer() {
    let mut chrome = toolbar();
    assert_eq!(names_shown(&mut chrome), 0);
    let button = toolbar_point(&chrome, "Panes", W, H);
    let mut point = |at| {
        let pointed = chrome.point_at(0, at, W, H);
        (pointed.covers, pointed.changed, names_shown(&mut chrome))
    };
    assert_eq!(point(Some(button)), (true, true, 1));
    assert_eq!(point(Some(button)), (true, false, 1));
    assert_eq!(point(Some((500.0, 400.0))), (false, true, 0));
    assert_eq!(point(Some(button)), (true, true, 1));
    assert_eq!(point(None), (false, true, 0));
    assert_eq!(point(None), (false, false, 0));
}

#[test]
fn a_toolbar_button_shows_its_name_when_the_keys_give_it_the_focus() {
    let mut chrome = toolbar();
    let button = {
        let dom = chrome.dom.borrow();
        let root = chrome.runner.window_root(chrome.projections[0]).unwrap();
        dom.all_with_class(root, "toolbar-command")[0]
    };
    chrome.runner.set_focus(chrome.projections[0], Some(button));
    chrome.show_focus(true);
    assert_eq!(names_shown(&mut chrome), 0, "a press alone shows no name");
    assert!(chrome.enter_area(ChromeArea::Toolbar, Some(button)));
    assert_eq!(names_shown(&mut chrome), 1);
    chrome.show_focus(false);
    assert_eq!(names_shown(&mut chrome), 0);
}
