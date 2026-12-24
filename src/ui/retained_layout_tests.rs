use super::*;

fn pane_dom(rows: usize) -> ScriptedDom {
    let mut dom = ScriptedDom::new();
    let root = dom.create_element(qual("div"));
    dom.set_attribute(root, qual("class"), "pane");
    dom.set_attribute(root, qual("style"), "width: 400px; height: 300px;");
    for i in 0..rows {
        let row = dom.create_element(qual("div"));
        dom.set_attribute(row, qual("class"), "grid-cell");
        let text = dom.create_text(&format!("row {i}"));
        dom.append_child(row, text);
        dom.append_child(root, row);
    }
    let document = dom.document();
    dom.append_child(document, root);
    dom
}

#[test]
fn repainting_an_unchanged_pane_does_not_rebuild_its_layout() {
    let mut dom = pane_dom(40);
    let mut retained = RetainedLayout::new();
    for _ in 0..10 {
        let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    }
    assert_eq!(
        retained.rebuilds(),
        1,
        "ten identical frames must build one layout, not ten"
    );
}

#[test]
fn a_resized_pane_rebuilds_once_and_then_settles() {
    let mut dom = pane_dom(8);
    let mut retained = RetainedLayout::new();
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 800, 600);
    assert_eq!(retained.rebuilds(), 2, "a new size reflows");
    for _ in 0..5 {
        let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 800, 600);
    }
    assert_eq!(retained.rebuilds(), 2, "and then settles at the new size");
}

#[test]
fn a_change_in_the_pane_keeps_its_layout() {
    let mut dom = pane_dom(4);
    let mut retained = RetainedLayout::new();
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    assert_eq!(retained.rebuilds(), 1);

    let first_row = dom.all_with_class(dom.document(), "grid-cell")[0];
    dom.set_attribute(first_row, qual("class"), "grid-row-selected");
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    assert_eq!(
        retained.rebuilds(),
        1,
        "an attribute batch restyles in place"
    );

    let root = dom.all_with_class(dom.document(), "pane")[0];
    let extra = dom.create_element(qual("div"));
    dom.set_attribute(extra, qual("class"), "grid-cell");
    dom.append_child(root, extra);
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    assert_eq!(retained.rebuilds(), 1, "a new node is laid out in place");
}

#[test]
fn a_change_in_another_window_leaves_this_one_alone() {
    let mut dom = pane_dom(4);
    let window = dom.all_with_class(dom.document(), "pane")[0];
    let other = dom.create_element(qual("div"));
    let document = dom.document();
    dom.append_child(document, other);
    let mut retained = RetainedLayout::new_at(Some(window));
    let _ = retained.native_scene_resources(&mut dom, CAMBIUM_SHEET, 400, 300);
    let painted = retained.native_paint_identity().unwrap();

    dom.set_attribute(other, qual("class"), "grid-cell");
    let (_, reused) = retained
        .native_scene_resources(&mut dom, CAMBIUM_SHEET, 400, 300)
        .unwrap();
    assert!(reused);
    assert!(std::rc::Rc::ptr_eq(
        &painted,
        &retained.native_paint_identity().unwrap()
    ));

    let row = dom.all_with_class(window, "grid-cell")[0];
    dom.set_attribute(row, qual("class"), "grid-row-selected");
    let (_, reused) = retained
        .native_scene_resources(&mut dom, CAMBIUM_SHEET, 400, 300)
        .unwrap();
    assert!(!reused);
    assert_eq!(retained.rebuilds(), 1);
}

#[test]
fn a_change_emptied_from_the_log_unseen_starts_over() {
    let mut dom = pane_dom(4);
    let window = dom.all_with_class(dom.document(), "pane")[0];
    let rows = dom.all_with_class(window, "grid-cell");
    let mut retained = RetainedLayout::new_at(Some(window));
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);

    dom.set_attribute(rows[0], qual("class"), "grid-row-selected");
    retained.note_changes(&dom);
    dom.drain_mutations(&mut Vec::new());
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    assert_eq!(retained.rebuilds(), 1, "a noted change keeps the layout");

    dom.set_attribute(rows[1], qual("class"), "grid-row-selected");
    dom.drain_mutations(&mut Vec::new());
    let _ = retained.scene(&mut dom, CAMBIUM_SHEET, 400, 300);
    assert_eq!(retained.rebuilds(), 2, "an unknown one does not");
}

#[test]
fn new_rows_and_a_new_size_keep_the_pane_where_it_was_scrolled() {
    let mut dom = pane_dom(200);
    let mut retained = RetainedLayout::new();
    let mut scroll = PaneScroll::new();
    scroll.nudge(0.0, 400.0);
    let _ = retained.scene_scrolled(&mut dom, CAMBIUM_SHEET, 400, 300, &mut scroll);
    let settled = scroll.offset();
    assert!(
        settled.1 > 0.0,
        "the fixture actually scrolled: {settled:?}"
    );

    let root = dom.all_with_class(dom.document(), "pane")[0];
    let extra = dom.create_element(qual("div"));
    dom.set_attribute(extra, qual("class"), "grid-cell");
    dom.append_child(root, extra);
    let _ = retained.scene_scrolled(&mut dom, CAMBIUM_SHEET, 400, 300, &mut scroll);
    assert_eq!(retained.rebuilds(), 1);
    assert_eq!(scroll.offset(), settled, "the new row left the offset");
    let _ = retained.scene_scrolled(&mut dom, CAMBIUM_SHEET, 380, 300, &mut scroll);
    assert_eq!(retained.rebuilds(), 2);
    assert_eq!(scroll.offset(), settled, "the new size left the offset");
}
