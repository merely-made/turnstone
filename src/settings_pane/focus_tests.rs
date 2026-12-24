use super::*;
use layout_dom_api::{LayoutDom, LayoutDomMut};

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
    pane.sync();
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
fn sliders_and_text_fields_can_be_seen() {
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().to_path_buf());
    pane.sync();
    let _ = pane.scene(WIDTH, HEIGHT, 1.0);
    let dom = pane.dom.borrow();
    let rect = |node| pane.layout.painted_rect(&dom, node).unwrap();
    let editing = |wanted: taproot::Selector| {
        let mut found = taproot::matching_estimated_fixture(&*dom, &wanted);
        found.retain(|node| {
            std::iter::successors(dom.parent(*node), |node| dom.parent(*node))
                .any(|node| dom.has_class(node, "setting-row"))
        });
        found
    };
    let tracks = editing(taproot::Selector::class("slider-track"));
    let thumbs = editing(taproot::Selector::class("slider-thumb"));
    assert!(!tracks.is_empty() && tracks.len() == thumbs.len());
    for (track, thumb) in tracks.into_iter().zip(thumbs) {
        let ((x, y, width, height), thumb) = (rect(track), rect(thumb));
        assert!(width > 150.0 && height > 4.0, "{width} by {height}");
        assert!(thumb.2 > height && thumb.3 > height);
        assert!((thumb.1 + thumb.3 / 2.0 - y - height / 2.0).abs() < 1.0);
        let middle = thumb.0 + thumb.2 / 2.0;
        assert!(middle >= x - 1.0 && middle <= x + width + 1.0);
    }
    let fields = editing(taproot::Selector::role("textbox"));
    assert!(!fields.is_empty());
    for field in fields {
        let (_, _, width, height) = rect(field);
        assert!(width > 150.0 && height >= 30.0, "{width} by {height}");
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
    pane.sync();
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
