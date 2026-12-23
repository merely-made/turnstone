use super::*;
use layout_dom_api::LayoutDomMut;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const STEPS: usize = 40;

fn tops(pane: &SettingsPane) -> (f32, f32) {
    let node = pane.runner.focus().expect("a control has the focus");
    let (_, y, _, height) = pane.layout.painted_rect(&pane.dom.borrow(), node).unwrap();
    (y, y + height)
}

#[test]
fn tab_scrolls_to_the_control_that_takes_the_focus() {
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().to_path_buf());
    pane.sync(WIDTH as f32, HEIGHT as f32);
    let _ = pane.scene(WIDTH, HEIGHT, 1.0);
    for (forward, steps) in [(true, STEPS), (false, STEPS - 1)] {
        for _ in 0..steps {
            pane.focus_traverse(forward);
            let _ = pane.scene(WIDTH, HEIGHT, 1.0);
            let (top, bottom) = tops(&pane);
            assert!(top >= -0.5 && bottom <= HEIGHT as f32 + 0.5, "{top} to {bottom}");
        }
        assert_eq!(pane.scroll.offset().1 > HEIGHT as f32, forward);
    }
}

#[test]
fn a_pane_inside_the_window_scrolls_to_the_focus_too() {
    let root = tempfile::tempdir().unwrap();
    let dom: DomHandle = Rc::new(RefCell::new(ScriptedDom::new()));
    let mount = cambium::RetainedMount::new(dom.clone());
    let mut pane = SettingsPane::new_in(Some(mount.clone()), root.path().to_path_buf(), None);
    let host = {
        let mut dom = dom.borrow_mut();
        let document = dom.document();
        let host = dom.create_element(cambium::html_qual("div"));
        dom.set_attribute(
            host,
            cambium::attr_qual("style"),
            "position:relative;overflow:hidden;width:640px;height:360px;",
        );
        dom.append_child(document, host);
        dom.append_child(host, mount.node());
        host
    };
    pane.sync(WIDTH as f32, HEIGHT as f32);
    let shared = Rc::new(RefCell::new(crate::ui::RetainedLayout::new_at(Some(host))));
    pane.bind_inline(&shared);
    let sheet = crate::ui::cambium_sheet(&ShellChromeConfig::default().appearance);
    let mut draw = |pane: &mut SettingsPane| {
        shared
            .borrow_mut()
            .scene(&mut dom.borrow_mut(), &sheet, WIDTH, HEIGHT);
        let _ = pane.scene(WIDTH, HEIGHT, 1.0);
    };
    draw(&mut pane);
    for _ in 0..STEPS {
        pane.key_inline(cambium::KeyEvent::new(cambium::Key::Named(
            cambium::NamedKey::Tab,
        )));
        pane.reveal_focus();
        draw(&mut pane);
        let (top, bottom) = tops(&pane);
        assert!(top >= -0.5 && bottom <= HEIGHT as f32 + 0.5, "{top} to {bottom}");
    }
    assert!(pane.scroll.offset().1 > HEIGHT as f32);
}
