use super::{Child, Shared, TreePage};
use cambium::{el, lens, map_action};
use turnstone::panes::roster::{
    self, RosterGraphSource, RosterPaneData, RosterState, RosterTarget,
};
use uuid::Uuid;

#[derive(Clone, PartialEq)]
pub(super) struct Props {
    source: RosterGraphSource,
    selection: Vec<Uuid>,
    current_page: Option<Uuid>,
    subgraphs: Vec<roster::SubgraphRow>,
    size: (u32, u32),
}

fn refresh(state: &mut RosterState<()>, props: &Props, shared: &Shared) {
    let canvas = shared.canvas.borrow();
    state.set_data(
        RosterPaneData::for_graph(
            props.source.id,
            canvas.graph(),
            props.selection.iter().copied(),
            |_| false,
        )
        .with_subgraphs(props.subgraphs.clone()),
    );
}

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
    let canvas = page.shared.canvas.borrow();
    let props = Props {
        source: RosterGraphSource::new(id, canvas.graph()),
        selection: canvas.selected_members(),
        current_page: page.current_page(),
        subgraphs: page
            .forme
            .as_ref()
            .expect("confirmed Roster owner")
            .stage
            .subgraphs
            .rows(&canvas),
        size,
    };
    let shared = page.shared.clone();
    let body = lens(
        |state: &mut RosterState<()>| {
            roster::view(state, Box::new(el("div", ())), std::convert::identity)
        },
        move |page: &mut TreePage| {
            let stage = &mut page.forme.as_mut().expect("mounted Roster owner").stage;
            let (last, state) = &mut stage.roster;
            if last.as_ref() != Some(&props) {
                if last.as_ref().is_none_or(|previous| {
                    previous.source != props.source
                        || previous.selection != props.selection
                        || previous.subgraphs != props.subgraphs
                }) {
                    refresh(state, &props, &shared);
                }
                state.set_current_page(props.current_page);
                state.sync_viewport(props.size.0 as f32, props.size.1 as f32);
                *last = Some(props.clone());
            }
            state
        },
    );
    Box::new(map_action(body, read))
}
