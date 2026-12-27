use crate::app::App;
use crate::panes::roster::{RosterInput, node_rows};
use std::borrow::Cow;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RosterRowAction {
    Header,
    Node(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterViewRow {
    pub text: String,
    pub action: RosterRowAction,
    pub selected: bool,
}

pub fn roster_rows(app: &App) -> Vec<RosterViewRow> {
    let selection: HashSet<_> = app.graph_runtimes.selected_members().into_iter().collect();
    let mut out = Vec::new();
    for row in node_rows(app.graph_runtimes.graph()) {
        if let Some(header) = row.section_header {
            out.push(RosterViewRow {
                text: header.to_owned(),
                action: RosterRowAction::Header,
                selected: false,
            });
        }
        out.push(RosterViewRow {
            text: row.title,
            action: RosterRowAction::Node(row.url),
            selected: selection.contains(&row.member),
        });
    }
    out
}

pub(crate) fn with_roster_input<R>(
    app: &App,
    pane: crate::panes::PaneId,
    read: impl FnOnce(Option<RosterInput<'_>>, Vec<incipit::roster::RosterRow>) -> R,
) -> R {
    let context = app.follower_context(pane);
    let graph_id = context.and_then(|context| context.graph).or_else(|| {
        (!app.has_pane_binding(pane))
            .then(|| app.graph_for_pane(pane))
            .flatten()
    });
    let Some((id, runtime)) =
        graph_id.and_then(|id| app.graph_runtimes.get(id).map(|runtime| (id, runtime)))
    else {
        return read(None, vec![]);
    };
    let map = match app.pane_binding_spec(pane).map(|spec| spec.context) {
        Some(crate::panes::ContextBinding::Follow(source))
            if matches!(
                app.pane_content(source),
                Some(crate::panes::PaneContent::Orrery)
            ) =>
        {
            Some(source)
        },
        _ => app.graph_pane_for_navigation(id),
    };
    let mut selection: Cow<'_, [uuid::Uuid]> = map
        .and_then(|map| app.graph_views.selected_members(map))
        .map_or_else(|| runtime.canvas.selected_members().into(), Cow::from);
    let parts = map
        .map(|map| app.graph_views.parts.roster(map, &mut selection))
        .unwrap_or_default();
    read(
        Some(RosterInput {
            id,
            canvas: &runtime.canvas,
            selection: &selection,
            current_page: app.current_page(id),
            subgraphs: Some(&runtime.subgraphs),
        }),
        parts,
    )
}

mod subgraphs;
pub(crate) use crate::panes::roster::SubgraphIndex;
