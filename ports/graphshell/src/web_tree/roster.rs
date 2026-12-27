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
    {
        return;
    }
    if target.is_part {
        if target.source == Some(roster::RosterGraphSource::new(id, page.shared.canvas.borrow().graph()))
            && !page.shared.remote_is_shown() && page.shared.parts.borrow_mut().choose(target.member) {
            super::document_parts::dispatch(page);
        }
    } else if target.matches(id, page.shared.canvas.borrow().graph()) {
        super::location::read_document(page, target.member);
    }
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
            let mut selection = std::borrow::Cow::Owned(canvas.selected_members());
            let parts = if shared.remote_is_shown() {Vec::new()} else {
                shared.parts.borrow().roster(super::document_parts::PANE, &mut selection)
            };
            stage.roster.bind_document_parts(parts);
            stage.roster.sync(
                Some(RosterInput {
                    id,
                    canvas: &canvas,
                    selection: &selection,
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
