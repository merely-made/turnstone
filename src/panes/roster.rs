use cambium::projection_table::{ProjectionTable, projection_table};
use cambium::{GridColumn, GridSpec, ShellSlot, TabStrip, el, lens, tab_strip};
use cartography::canvas::Canvas;
use incipit::roster::RosterTab;
use kernel::graph::Graph;
use std::collections::HashSet;
use uuid::Uuid;

use super::GraphId;

mod place;
mod projection;
mod rows;
mod sort;
mod subgraphs;
mod tabs;
pub(crate) use rows::{RosterRows, node_rows};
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

#[derive(Clone)]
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

#[derive(Clone, Copy)]
pub struct RosterInput<'a> {
    pub id: GraphId,
    pub canvas: &'a Canvas,
    pub selection: &'a [Uuid],
    pub current_page: Option<Uuid>,
    pub subgraphs: Option<&'a SubgraphIndex>,
}

#[derive(Default)]
pub(crate) struct Selection {
    order: Vec<Uuid>,
    members: HashSet<Uuid>,
}

impl Selection {
    pub(crate) fn read(&mut self, selection: &[Uuid]) {
        if self.order != selection {
            self.order = selection.to_vec();
            self.members = selection.iter().copied().collect();
        }
    }

    fn holds(&self, member: Uuid) -> bool {
        self.members.contains(&member)
    }
}

pub struct RosterState<B> {
    pub(crate) binding: B,
    pub(crate) tabs: TabStrip,
    pub(crate) rows: RosterRows,
    pub(crate) source: Option<RosterGraphSource>,
    pub(crate) projection: projection::RosterProjection,
    pub(crate) current_page: Option<Uuid>,
    pub(crate) selection: Selection,
    sorts: [sort::SortedTab; 4],
    places: [place::Place; 4],
    around: place::Around,
    shown: usize,
    pub(crate) viewport_w: f32,
    pub(crate) viewport_h: f32,
}

impl<B> RosterState<B> {
    pub fn new(binding: B) -> Self {
        Self {
            binding,
            tabs: TabStrip::new(0).with_label("Roster"),
            rows: RosterRows::default(),
            source: None,
            projection: Default::default(),
            current_page: None,
            selection: Selection::default(),
            sorts: Default::default(),
            places: Default::default(),
            around: Default::default(),
            shown: 0,
            viewport_w: 0.0,
            viewport_h: 0.0,
        }
    }

    pub fn sync(&mut self, input: Option<RosterInput<'_>>, w: f32, h: f32) {
        self.viewport_w = w;
        self.viewport_h = h;
        let source = input.map(|input| RosterGraphSource::new(input.id, input.canvas.graph()));
        if self.source.map(|held| held.id) != source.map(|read| read.id) {
            self.places = Default::default();
        }
        self.source = source;
        self.current_page = input.and_then(|input| input.current_page);
        self.selection
            .read(input.map_or(&[], |input| input.selection));
        let generation = self.rows.generation();
        match input {
            Some(input) => self
                .rows
                .read(&input, self.row_tab().unwrap_or(RosterTab::Nodes)),
            None => self.rows.clear(),
        }
        self.settle(generation);
        self.sync_projection();
    }

    fn row_tab(&self) -> Option<RosterTab> {
        RosterTab::ALL.get(self.tabs.selected).copied()
    }

    #[cfg(test)]
    pub(crate) fn selected_nodes(&self) -> Vec<Uuid> {
        self.rows
            .nodes
            .iter()
            .flatten()
            .map(|row| row.member)
            .filter(|member| self.selection.holds(*member))
            .collect()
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
        ..place::rows_spec()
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
        index => tabs::grid(
            state,
            RosterTab::ALL[index.min(RosterTab::ALL.len() - 1)],
            navigate,
        ),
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
