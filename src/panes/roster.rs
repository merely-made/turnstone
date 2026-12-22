use cambium::projection_table::{ProjectionTable, projection_table};
use cambium::{GridColumn, GridSpec, ShellSlot, TabStrip, el, lens, tab_strip};
use incipit::roster::{
    FieldRow, FieldRowInput, LinkRow, LinkRowInput, NodeRowInput, RosterRow, build_field_rows,
    build_link_rows, build_node_rows,
};
use kernel::graph::Graph;
use std::collections::HashSet;
use uuid::Uuid;

use super::GraphId;

mod projection;
mod sort;
mod subgraphs;
mod tabs;
pub use subgraphs::SubgraphIndex;

pub(crate) const TABLE_TAB: usize = 4;
pub(crate) const ROSTER_TABS: [&str; 5] = ["Nodes", "Links", "Subgraphs", "Fields", "Table"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RosterGraphSource {
    pub id: GraphId,
    pub revision: u64,
    pub content_revision: u64,
}

impl RosterGraphSource {
    pub fn new(id: GraphId, graph: &Graph) -> Self {
        Self {
            id,
            revision: graph.revision(),
            content_revision: graph.content_revision(),
        }
    }
}

pub struct RosterTarget {
    pub source: Option<RosterGraphSource>,
    pub member: Uuid,
    pub url: String,
}

impl cambium::Action for RosterTarget {}

impl RosterTarget {
    pub fn matches(&self, owner: GraphId, graph: &Graph) -> bool {
        self.source == Some(RosterGraphSource::new(owner, graph))
            && graph
                .get_node_by_id(self.member)
                .is_some_and(|(_, node)| node.url() == self.url)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubgraphRow {
    pub(crate) name: String,
    pub(crate) source: String,
    pub(crate) count: Option<usize>,
}

#[derive(Default)]
pub struct RosterPaneData {
    current_page: Option<Uuid>,
    source: Option<RosterGraphSource>,
    rows: Vec<RosterRow>,
    links: Vec<LinkRow>,
    fields: Vec<FieldRow>,
    subgraphs: Option<Vec<SubgraphRow>>,
}

impl RosterPaneData {
    pub fn for_graph(
        id: GraphId,
        graph: &Graph,
        selection: impl IntoIterator<Item = Uuid>,
        is_open: impl Fn(Uuid) -> bool,
    ) -> Self {
        let selection = selection.into_iter().collect();
        Self {
            source: Some(RosterGraphSource::new(id, graph)),
            current_page: None,
            rows: node_rows(graph, &selection, is_open),
            links: link_rows(graph, &selection),
            fields: field_rows(graph),
            subgraphs: None,
        }
    }

    pub fn with_current_page(mut self, member: Option<Uuid>) -> Self {
        self.current_page = member;
        self
    }

    pub fn with_subgraphs(mut self, rows: Vec<SubgraphRow>) -> Self {
        self.subgraphs = Some(rows);
        self
    }
}

pub(crate) fn node_rows(
    graph: &Graph,
    selection: &HashSet<Uuid>,
    is_open: impl Fn(Uuid) -> bool,
) -> Vec<RosterRow> {
    build_node_rows(
        graph
            .nodes()
            .map(|(key, node)| NodeRowInput {
                member: node.id,
                title: graph.node_display_label(key),
                url: node.url().to_owned(),
                content_type: node.media_type.clone(),
                tags: graph
                    .node_content_tags(key)
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
                selected: selection.contains(&node.id),
                open: is_open(node.id),
            })
            .collect(),
    )
}

fn link_rows(graph: &Graph, selection: &HashSet<Uuid>) -> Vec<LinkRow> {
    let mut inputs = Vec::new();
    for (from_key, from_node) in graph.nodes() {
        let source_title = graph.node_display_label(from_key);
        for (to_key, _, relation) in graph.projected_outgoing_relations(from_key) {
            let Some(to_node) = graph.get_node(to_key) else {
                continue;
            };
            let target_title = graph.node_display_label(to_key);
            let selected = selection.contains(&from_node.id) || selection.contains(&to_node.id);
            for statement in relation.payload().held_assertions() {
                inputs.push(LinkRowInput {
                    from: from_node.id,
                    to: to_node.id,
                    assertion_id: statement.statement_id.clone(),
                    source_title: source_title.clone(),
                    source_url: from_node.url().to_owned(),
                    target_title: target_title.clone(),
                    target_url: to_node.url().to_owned(),
                    kind: kernel::graph::RelationTerm::predicate(&statement.predicate),
                    source_label: statement.label.clone(),
                    editable: false,
                    selected,
                });
            }
        }
    }
    build_link_rows(inputs)
}

fn field_rows(graph: &Graph) -> Vec<FieldRow> {
    build_field_rows(
        graphshell_host::field_inspection::field_roster(graph)
            .into_iter()
            .map(|field| FieldRowInput {
                hidden: !field.is_active(),
                id: field.id,
                name: field.name,
                definition: field.definition,
                extent: field.extent,
                selected: false,
                strength: 1.0,
            })
            .collect(),
    )
}

pub struct RosterState<B> {
    current_page: Option<Uuid>,
    pub(crate) binding: B,
    pub(crate) tabs: TabStrip,
    pub(crate) rows: Vec<RosterRow>,
    links: Vec<LinkRow>,
    fields: Vec<FieldRow>,
    subgraphs: Option<Vec<SubgraphRow>>,
    pub(crate) source: Option<RosterGraphSource>,
    pub(crate) projection: projection::RosterProjection,
    sorts: [sort::TabSort; 4],
    pub(crate) viewport_w: f32,
    pub(crate) viewport_h: f32,
}

impl<B> RosterState<B> {
    pub fn new(binding: B) -> Self {
        Self {
            current_page: None,
            binding,
            tabs: TabStrip::new(0).with_label("Roster"),
            rows: Vec::new(),
            links: Vec::new(),
            fields: Vec::new(),
            subgraphs: Some(Vec::new()),
            source: None,
            projection: Default::default(),
            sorts: Default::default(),
            viewport_w: 0.0,
            viewport_h: 0.0,
        }
    }

    pub fn set_data(&mut self, data: RosterPaneData) {
        self.current_page = data.current_page;
        self.source = data.source;
        self.rows = data.rows;
        self.links = data.links;
        self.fields = data.fields;
        self.subgraphs = data.subgraphs;
    }

    pub fn set_current_page(&mut self, member: Option<Uuid>) {
        self.current_page = member;
    }

    pub fn sync_viewport(&mut self, w: f32, h: f32) {
        self.viewport_w = w;
        self.viewport_h = h;
        self.sync_projection();
    }
}

pub(crate) fn roster_spec(viewport_w: f32) -> GridSpec {
    let (node_w, address_w) = if viewport_w.is_finite() && viewport_w > 160.0 {
        let node_w = (viewport_w * 0.40).floor().max(88.0);
        let address_w = (viewport_w - node_w).max(72.0);
        (node_w, address_w)
    } else {
        (240.0, 360.0)
    };
    GridSpec {
        columns: vec![
            GridColumn::new("Node", node_w),
            GridColumn::new("Address", address_w),
        ],
        row_height: 26.0,
        header_height: 28.0,
        overscan: 4,
    }
}

pub fn view<B: 'static, A: cambium::Action + 'static>(
    state: &RosterState<B>,
    binding: ShellSlot<RosterState<B>, A>,
    navigate: fn(RosterTarget) -> A,
) -> ShellSlot<RosterState<B>, A> {
    let strip = lens(
        |tabs: &mut TabStrip| tab_strip::<A>(tabs, &ROSTER_TABS),
        |state: &mut RosterState<B>| &mut state.tabs,
    );
    let body: ShellSlot<RosterState<B>, A> = match state.tabs.selected {
        TABLE_TAB if state.projection.table.is_some() => Box::new(lens(
            |table: &mut ProjectionTable| projection_table::<A>(table),
            |state: &mut RosterState<B>| state.projection.table.as_mut().unwrap(),
        )),
        TABLE_TAB => tabs::empty(if state.source.is_some() {
            "Could not open the graph table."
        } else {
            "No graph is bound to this Roster."
        }),
        _ => tabs::grid(state, navigate),
    };
    Box::new(
        el::<_, RosterState<B>, A>("div", (binding, strip, body))
            .attr("class", "pane roster-pane")
            .attr(
                "style",
                format!(
                    "width: {}px; height: {}px;",
                    state.viewport_w, state.viewport_h
                ),
            ),
    )
}
