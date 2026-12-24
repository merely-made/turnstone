use std::cmp::Reverse;
use std::collections::BTreeSet;

use cartography::canvas::{MapOutline, OutlineChange};
use kernel::graph::{Graph, NodeKey};
use sprigging::{GraphCanvas, GraphGlyphNode, Size};

use super::*;
use crate::sections::{SectionActivate, SectionRow};

#[cfg(test)]
mod tests;

const REACH: f32 = 22.0;
const SMALLEST_DOT: f32 = 1.25;
const MOST_SYNCS_BEHIND: u32 = 30;

type Asked = (Option<NodeKey>, Option<NodeKey>, usize);

#[derive(Clone, Copy, Default)]
struct Frame {
    left: f32,
    top: f32,
    span: f32,
}

impl Frame {
    fn around(places: impl Iterator<Item = (f32, f32)>) -> Self {
        let empty = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let (left, top, right, bottom) =
            places.fold(empty, |(left, top, right, bottom), (x, y)| {
                (left.min(x), top.min(y), right.max(x), bottom.max(y))
            });
        let span = (right - left).max(bottom - top).max(1e-3);
        Self { left, top, span }
    }

    fn of(&self, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - self.left) / self.span, (y - self.top) / self.span)
    }
}

fn dot_radius(pages: usize, (width, height): (u32, u32)) -> f32 {
    let room = width as f32 * height as f32 / pages.max(1) as f32;
    ((0.2 * room.sqrt()).clamp(SMALLEST_DOT, 5.0) * 4.0).round() / 4.0
}

fn shown_state(content: &NodeContent) -> NodeState {
    match content {
        NodeContent::Live
        | NodeContent::Requested
        | NodeContent::AwaitingInput
        | NodeContent::AwaitingCustody
        | NodeContent::AwaitingIdentity
        | NodeContent::AwaitingTrust => NodeState::Open,
        NodeContent::Failed(_) | NodeContent::Refused(_) => NodeState::Closed,
        _ => NodeState::Idle,
    }
}

fn shown_states(app: &App) -> Vec<(NodeKey, NodeState)> {
    let graph = app.graph_runtimes.graph();
    let mut states: Vec<_> = app
        .content
        .states()
        .map(|(id, content)| (id, shown_state(content)))
        .filter(|(_, state)| *state != NodeState::Idle)
        .filter_map(|(id, state)| Some((graph.get_node_key_by_id(id)?, state)))
        .collect();
    states.sort_unstable_by_key(|(page, _)| *page);
    states
}

#[derive(Default)]
pub(super) struct Overview {
    outline: MapOutline,
    frame: Frame,
    pages: usize,
    states: Vec<(NodeKey, NodeState)>,
    asked: Option<Asked>,
    buttons: Vec<(NodeKey, (f32, f32))>,
    behind: bool,
    syncs_behind: u32,
    wants_frame: bool,
    selected: Option<NodeKey>,
    hovered: Option<NodeKey>,
}

impl Overview {
    pub(super) fn leaf() -> Box<GraphCanvas> {
        let nowhere = Size {
            width: 0.0,
            height: 0.0,
        };
        Box::new(GraphCanvas::new(Vec::new(), Vec::new(), nowhere))
    }

    fn follow(
        &mut self,
        app: &App,
        leaf: &mut GraphCanvas,
        size: (u32, u32),
        focused: Option<NodeKey>,
    ) {
        let canvas = app.graph_runtimes.active_canvas();
        let limits = app.project.overview_limits();
        let change = canvas.outline(&mut self.outline);
        let moved = change != OutlineChange::Nothing;
        if moved {
            self.pages = self.outline.places().flatten().count();
            self.frame = Frame::around(self.outline.places().flatten());
        }
        let states = shown_states(app);
        let radius = dot_radius(self.pages, size);
        let look = (leaf.node_radius, leaf.most_edges);
        if moved || states != self.states || look != (radius, limits.links) {
            self.states = states;
            leaf.node_radius = radius;
            leaf.node_spacing = if radius > SMALLEST_DOT {
                0.5
            } else {
                1.5 * radius
            };
            leaf.most_edges = limits.links;
            match change {
                OutlineChange::Pages => {
                    leaf.set_graph(self.dots().collect(), self.outline.links().to_vec());
                },
                OutlineChange::Places | OutlineChange::Nothing => leaf.set_nodes(self.dots()),
            }
        }
        self.selected = canvas.first_selected();
        self.mark(leaf);

        let asked = (self.selected, focused, limits.buttons);
        let choose = self.asked.replace(asked) != Some(asked) || change == OutlineChange::Pages;
        if choose {
            let chosen = self.chosen(asked).into_iter();
            self.buttons = chosen.map(|page| (page, (0.0, 0.0))).collect();
        }
        self.behind |= moved;
        self.syncs_behind += u32::from(self.behind);
        let settling = canvas.is_settling();
        let rests = !moved && !settling;
        if choose || (self.behind && (rests || self.syncs_behind > MOST_SYNCS_BEHIND)) {
            for (page, at) in &mut self.buttons {
                if let Some(place) = self.outline.place(*page) {
                    *at = self.frame.of(place);
                }
            }
            (self.behind, self.syncs_behind) = (false, 0);
        }
        self.wants_frame = self.behind && !settling;
    }

    fn dots(&self) -> impl Iterator<Item = GraphGlyphNode> {
        let idle = state_color(&NodeState::Idle);
        let mut states = self.states.iter().peekable();
        self.outline
            .places()
            .enumerate()
            .map(move |(row, place)| {
                let (x, y) = place.map_or((f32::NAN, f32::NAN), |at| self.frame.of(at));
                let state = states.next_if(|(page, _)| page.index() == row);
                let color = state.map_or(idle, |(_, state)| state_color(state));
                GraphGlyphNode { x, y, color }
            })
    }

    fn mark(&self, leaf: &mut GraphCanvas) {
        let row = |page: NodeKey| page.index() as u32;
        leaf.set_emphasis(self.selected.map(row), None, self.hovered.map(row));
    }

    fn chosen(&self, (selected, focused, most): Asked) -> BTreeSet<NodeKey> {
        let placed = |page: &NodeKey| self.outline.place(*page).is_some();
        if self.pages <= most {
            let rows = 0..self.outline.places().len();
            return rows.map(NodeKey::new).filter(placed).collect();
        }
        let page = |row: u32| NodeKey::new(row as usize);
        let neighbours = self.outline.links().iter().filter_map(|&(from, to)| {
            let (from, to) = (page(from), page(to));
            match selected? {
                held if held == from => Some(to),
                held if held == to => Some(from),
                _ => None,
            }
        });
        let wanted = selected
            .into_iter()
            .chain(focused)
            .chain(neighbours)
            .chain(self.most_linked(most));
        let mut chosen = BTreeSet::new();
        for page in wanted.filter(placed) {
            if chosen.len() == most {
                break;
            }
            chosen.insert(page);
        }
        chosen
    }

    fn most_linked(&self, most: usize) -> impl Iterator<Item = NodeKey> {
        let mut links = vec![0_u32; self.outline.places().len()];
        for &(from, to) in self.outline.links() {
            links[from as usize] += 1;
            links[to as usize] += 1;
        }
        let ranked = links.into_iter().enumerate();
        let ranked = ranked.map(|(row, links)| (Reverse(links), row)).collect();
        crate::session::first_in_order(ranked, most)
            .into_iter()
            .map(|(_, row)| NodeKey::new(row))
    }

    fn nodes(&self, graph: &Graph) -> Vec<GraphCanvasNode<Uuid, NodeState>> {
        let state = |page: NodeKey| {
            let held = self.states.binary_search_by_key(&page, |(page, _)| *page);
            held.map_or(NodeState::Idle, |at| self.states[at].1)
        };
        self.buttons
            .iter()
            .filter_map(|&(page, position)| {
                let node = graph.get_node(page)?;
                Some(GraphCanvasNode {
                    id: node.id,
                    kind: state(page),
                    position,
                    label: graph.node_display_label(page),
                    key: Some(node.url().to_owned()),
                })
            })
            .collect()
    }

    fn label(&self, name: &str) -> String {
        let (buttons, pages) = (self.buttons.len(), self.pages);
        if buttons < pages {
            format!("{name}, {buttons} of {pages} pages")
        } else {
            name.to_owned()
        }
    }
}

impl SwatchPane {
    pub(super) fn sync_overview(&mut self, app: &App, pane_w: f32, pane_h: f32) {
        let (sections, admission) = self.overview_sections(app);
        let (swatch_h, width, height) = picture_box(pane_w, pane_h, sections.is_empty());
        let focused = self.focused_button();
        let (Some(overview), Some(leaf)) = (
            &mut self.overview,
            self.registry
                .get_mut_as::<GraphCanvas>(&self.preset.leaf_key),
        ) else {
            return;
        };
        let page = focused.and_then(|index| Some(overview.buttons.get(index)?.0));
        overview.follow(app, leaf, (width, height), page);

        let graph = app.graph_runtimes.graph();
        let held = self.runner.state();
        let mut swatch = held.swatch.clone();
        swatch.graph.nodes = overview.nodes(graph);
        swatch.selected = overview.selected.and_then(|page| Some(graph.get_node(page)?.id));
        swatch.label = overview.label(self.preset.label);
        swatch.node_radius = leaf.node_radius;
        (swatch.width, swatch.height) = (width, height);
        let link_page = held.link_page.clone();
        let link_page = link_page.filter(|page| Some(page.admission) == admission);
        if swatch == held.swatch
            && link_page == held.link_page
            && sections == held.sections
            && (pane_w, pane_h, swatch_h) == (held.viewport_w, held.viewport_h, held.swatch_h)
        {
            return;
        }
        let index = overview
            .buttons
            .iter()
            .position(|(button, _)| Some(*button) == page);
        self.runner.update(|state| {
            state.activate_of = swatch
                .graph
                .nodes
                .iter()
                .filter_map(|node| Some((node.id, SwatchActivate::Open(node.key.clone()?))))
                .collect();
            state.swatch = swatch;
            state.link_page = link_page;
            state.sections = sections;
            state.viewport_w = pane_w;
            state.viewport_h = pane_h;
            state.swatch_h = swatch_h;
        });
        if page.is_some() && index != focused {
            let button = index.and_then(|index| self.button(index));
            self.runner.set_focus(button);
        }
    }

    fn overview_sections(&mut self, app: &App) -> (Vec<Section>, Option<Uuid>) {
        let mut sections = self.provided_sections(app);
        let Some((admission, source, reading)) = app
            .graph_runtimes
            .focused_member()
            .and_then(|member| app.graph_runtimes.graph().get_node_by_id(member))
            .and_then(|(_, node)| app.content.linked_reading(node.id, node.url()))
        else {
            self.linked_rows = Default::default();
            return (sections, None);
        };
        let passages: Vec<_> = reading
            .passages
            .iter()
            .map(|passage| SectionRow {
                id: Some(passage.note.clone()),
                text: passage.label(),
                activate: Some(SectionActivate::Open(passage.address.to_string())),
            })
            .collect();
        if !passages.is_empty() {
            sections.push(("annotated-passages", "Annotated passages", passages));
        }
        let page = self.runner.state().link_page.as_ref();
        let links = self.linked_rows.get(admission, source, reading, page);
        if !links.is_empty() {
            sections.push(("linked-records", "Linked records", links.to_vec()));
        }
        (sections, Some(admission))
    }

    pub(crate) fn wants_frame(&self) -> bool {
        self.overview.as_ref().is_some_and(|held| held.wants_frame)
    }

    pub(crate) fn press(
        &mut self,
        app: &App,
        x: f32,
        y: f32,
        w: u32,
        h: u32,
    ) -> Vec<SwatchIntent> {
        let hit = self.hit(x, y, w, h);
        let Some(point) = self.picture_point(hit, (x, y)) else {
            return self.click(x, y, w, h);
        };
        self.page_near(point)
            .and_then(|page| app.graph_runtimes.graph().get_node(page))
            .map(|page| SwatchIntent::Activate(SwatchActivate::Open(page.url().to_owned())))
            .into_iter()
            .collect()
    }

    pub(super) fn picture_point(
        &self,
        hit: Option<NodeId>,
        (x, y): (f32, f32),
    ) -> Option<(f32, f32)> {
        self.overview.as_ref()?;
        let dom = self.dom.borrow();
        let class = |node| dom.attribute(node, &Default::default(), &"class".into());
        let mut at = hit?;
        while class(at) != Some("graph-canvas-swatch") {
            if class(at) == Some("graph-canvas-swatch-expand") {
                return None;
            }
            at = dom.parent(at)?;
        }
        let picture = dom.dom_children(at).next()?;
        let (left, top, width, _) = self.layout.painted_rect(&dom, picture)?;
        let scale = width / self.runner.state().swatch.width as f32;
        Some(((x - left) / scale, (y - top) / scale))
    }

    pub(super) fn page_near(&mut self, point: (f32, f32)) -> Option<NodeKey> {
        let swatch = &self.runner.state().swatch;
        let size = Size {
            width: swatch.width as f32,
            height: swatch.height as f32,
        };
        let leaf = self
            .registry
            .get_mut_as::<GraphCanvas>(&self.preset.leaf_key)?;
        leaf.nearest_node(point, size, REACH).map(NodeKey::new)
    }

    pub(super) fn mark_hovered(&mut self, page: Option<NodeKey>) -> bool {
        let Some(overview) = self.overview.as_mut().filter(|held| held.hovered != page) else {
            return false;
        };
        overview.hovered = page;
        if let Some(leaf) = self
            .registry
            .get_mut_as::<GraphCanvas>(&self.preset.leaf_key)
        {
            overview.mark(leaf);
        }
        true
    }

    fn focused_button(&self) -> Option<usize> {
        let node = self.runner.focus()?;
        let dom = self.dom.borrow();
        let said = |name: &str| dom.attribute(node, &Default::default(), &name.into());
        said("class")
            .is_some_and(|class| class.contains("graph-canvas-swatch-node"))
            .then(|| said("data-node-index")?.parse().ok())?
    }

    fn button(&self, index: usize) -> Option<NodeId> {
        let dom = self.dom.borrow();
        dom.all_with_class(self.root(&dom), "graph-canvas-swatch-node")
            .into_iter()
            .nth(index)
    }
}
