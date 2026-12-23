use super::*;

pub(super) fn chrome_card_row_metrics(
    text: &str,
    review: bool,
    appearance: &crate::shell_services::AppearanceConfig,
) -> (f32, f32) {
    use cambium::View;
    let dom: cambium::DomHandle = std::rc::Rc::new(std::cell::RefCell::new(ScriptedDom::new()));
    let mut ctx = cambium::GenetCtx::new(dom.clone());
    let input = cambium::el::<_, (), ()>(
        "div",
        cambium::caret_field_children::<(), ()>(&cambium::TextInput::new("x"), &[]),
    )
    .attr("class", "omni-input");
    let row_view = cambium::el::<_, (), ()>("div", text.to_owned()).attr(
        "class",
        if review {
            "omni-row omni-row-review"
        } else {
            "omni-row"
        },
    );
    let view = cambium::el::<_, (), ()>("div", (input, row_view))
        .attr("class", "omni")
        .attr("style", format!("width: {CARD_W}px;"));
    let (card, _state) = view.build(&mut ctx, &mut ());
    let mut dom = dom.borrow_mut();
    let root = dom.document();
    dom.append_child(root, card.node);
    let row = dom.all_with_class(root, "omni-row")[0];
    let snapshot = LiverySnapshot::new(
        &cambium_rootstock::WindowDom::document(&dom),
        &chrome_sheet(appearance),
        (CARD_W as u32, 16_384),
    );
    let row_height = snapshot
        .fragments()
        .get(row)
        .expect("chrome row is laid out")
        .height;
    let card_height = snapshot
        .fragments()
        .get(card.node)
        .expect("chrome card is laid out")
        .height;
    (row_height, card_height - row_height)
}
