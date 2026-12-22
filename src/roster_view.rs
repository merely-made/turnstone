use crate::app::App;
use crate::content::NodeContent;
use crate::panes::roster::{RosterPaneData, node_rows};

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
    let graph = app.graph_runtimes.graph();
    let selection = app.graph_runtimes.selected_members().into_iter().collect();

    let rows = node_rows(graph, &selection, |member| {
        matches!(app.content.get(member), Some(NodeContent::Live))
    });

    let mut out = Vec::new();
    for row in rows {
        if let Some(header) = row.section_header {
            out.push(RosterViewRow {
                text: header,
                action: RosterRowAction::Header,
                selected: false,
            });
        }
        out.push(RosterViewRow {
            text: row.title,
            action: RosterRowAction::Node(row.url),
            selected: row.selected,
        });
    }
    out
}

pub(crate) fn roster_data_for_pane(app: &App, pane: crate::panes::PaneId) -> RosterPaneData {
    let context = app.follower_context(pane);
    let graph_id = context.and_then(|context| context.graph).or_else(|| {
        (!app.has_pane_binding(pane))
            .then(|| app.graph_for_pane(pane))
            .flatten()
    });
    let Some((id, runtime)) =
        graph_id.and_then(|id| app.graph_runtimes.get(id).map(|runtime| (id, runtime)))
    else {
        return RosterPaneData::default();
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
    let selection = map
        .and_then(|map| app.graph_views.selected_members(map))
        .map_or_else(|| runtime.canvas.selected_members(), <[_]>::to_vec);
    RosterPaneData::for_graph(id, runtime.canvas.graph(), selection, |member| {
        matches!(app.content.get(member), Some(NodeContent::Live))
    })
    .with_current_page(app.current_page(id))
    .with_subgraphs(runtime.subgraphs.rows(&runtime.canvas))
}

mod subgraphs;
pub(crate) use crate::panes::roster::SubgraphIndex;
