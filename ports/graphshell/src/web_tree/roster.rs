use super::{Child, Shared, TreePage};
use cambium::{component, el};
use turnstone::panes::GraphId;
use turnstone::panes::roster::{
    self, RosterGraphSource, RosterPaneData, RosterState, RosterTarget,
};
use uuid::Uuid;

#[derive(PartialEq)]
struct Props {
    source: RosterGraphSource,
    focus: Option<Uuid>,
    size: (u32, u32),
}

fn owner(page: &TreePage) -> Option<GraphId> {
    let session = page.forme.as_ref()?.model().document.graph_id;
    let product = page.product.as_ref()?;
    if page.shared.remote_is_shown()
        || product.session.parse::<Uuid>().ok()? != session
        || product.actual_session().is_some_and(|id| id != session)
    {
        return None;
    }
    Some(GraphId::from_uuid(session))
}

fn refresh(state: &mut RosterState<()>, props: &Props, shared: &Shared) {
    let canvas = shared.canvas.borrow();
    state.set_data(RosterPaneData::for_graph(
        props.source.id,
        canvas.graph(),
        props.focus,
        |_| false,
    ));
}

fn read(page: &mut TreePage, target: RosterTarget) {
    let Some(id) = owner(page) else {
        return;
    };
    if page.shared.selection_locked()
        || page.product.as_ref().is_none_or(|p| p.selection_locked())
        || page
            .forme
            .as_ref()
            .is_none_or(|p| p.saving || p.retry.is_some())
        || !target.matches(id, page.shared.canvas.borrow().graph())
    {
        return;
    }
    super::location::read_document(page, target.member);
}

pub(super) fn view(page: &TreePage, size: (u32, u32)) -> Child {
    let Some(id) = owner(page) else {
        return Box::new(
            el("div", "The Roster source is unavailable.").attr("class", "pane-empty"),
        );
    };
    let canvas = page.shared.canvas.borrow();
    let props = Props {
        source: RosterGraphSource::new(id, canvas.graph()),
        focus: canvas.focused_member(),
        size,
    };
    let initial = page.shared.clone();
    let current = page.shared.clone();
    Box::new(
        component(
            props,
            move |props| {
                let mut state = RosterState::new(());
                refresh(&mut state, props, &initial);
                state.sync_viewport(props.size.0 as f32, props.size.1 as f32);
                state
            },
            move |prev, next, state| {
                if prev.source != next.source || prev.focus != next.focus {
                    refresh(state, next, &current);
                }
                state.sync_viewport(next.size.0 as f32, next.size.1 as f32);
            },
            |_, state| roster::view(state, Box::new(el("div", ())), std::convert::identity),
            read,
        )
        .memo(),
    )
}
