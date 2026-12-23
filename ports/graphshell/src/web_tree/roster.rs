use super::{Child, TreePage};
use cambium::{el, lens, map_action};
use turnstone::panes::roster::{self, RosterInput, RosterState, RosterTarget};

fn read(page: &mut TreePage, target: RosterTarget) {
    let Some(id) = page.reading_graph() else {
        return;
    };
    if page.shared.selection_locked()
        || page.product.as_ref().is_none_or(|p| p.selection_locked())
        || page.forme.as_ref().is_none_or(|p| !p.available())
        || !target.matches(id, page.shared.canvas.borrow().graph())
    {
        return;
    }
    super::location::read_document(page, target.member);
}

pub(super) fn view(page: &TreePage, size: (u32, u32)) -> Child {
    let Some(id) = page.reading_graph() else {
        return Box::new(
            el("div", "The Roster source is unavailable.").attr("class", "pane-empty"),
        );
    };
    let current_page = page.current_page();
    let shared = page.shared.clone();
    let body = lens(
        |state: &mut RosterState<()>| {
            roster::view(state, Box::new(el("div", ())), std::convert::identity)
        },
        move |page: &mut TreePage| {
            let stage = &mut page.forme.as_mut().expect("mounted Roster owner").stage;
            let canvas = shared.canvas.borrow();
            stage.roster.sync(
                Some(RosterInput {
                    id,
                    canvas: &canvas,
                    selection: &canvas.selected_members(),
                    current_page,
                    subgraphs: Some(&stage.subgraphs),
                }),
                size.0 as f32,
                size.1 as f32,
            );
            &mut stage.roster
        },
    );
    Box::new(map_action(body, read))
}
