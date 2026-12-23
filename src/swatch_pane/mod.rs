mod inspection;
mod linked;
pub(crate) use linked::LinkPage;
mod data_navigation;
mod neighborhood;
mod overview;
pub(crate) use neighborhood::{NeighborhoodRead, NeighborhoodReply};
mod presets;
mod signature;
pub(crate) mod validation;
use inspection::project_inspection;
pub(crate) use neighborhood::{
    JsonLdHtmlError, JsonLdProcessingStrictness, JsonLdScriptSelection, document_base,
    extract_json_ld_blocks, interpret_blocks, process_html_json_ld,
};
pub(crate) use neighborhood::{Passage, RESOURCE_NEIGHBORHOOD};
use presets::state_color;
pub use presets::{GLOSS_MINIMAP, OVERMAP_LINEAGE, ProjectionPreset};

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, GraphCanvasEdge, GraphCanvasEvent,
    GraphCanvasNode, GraphCanvasSubgraph, GraphCanvasSwatch, graph_canvas,
};
use cartography::canvas::NodeState;
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;
use sprigging::{LeafRegistry, RenderedLeaves};
use uuid::Uuid;

use crate::app::App;
use crate::content::NodeContent;

const SWATCH_PAD: f32 = 12.0;
const SECTIONS_CLASS: &str = "swatch-sections";
const SWATCH_FRACTION: f32 = 0.55;

fn picture_box(pane_w: f32, pane_h: f32, alone: bool) -> (f32, u32, u32) {
    let swatch_h = if alone {
        pane_h
    } else {
        (pane_h * SWATCH_FRACTION).max(64.0)
    };
    let inside = |length: f32| (length - 2.0 * SWATCH_PAD).max(32.0) as u32;
    (swatch_h, inside(pane_w), inside(swatch_h))
}

#[derive(Clone, Debug, PartialEq)]
pub enum SwatchActivate {
    Open(String),
    Switch(crate::panes::SessionId),
    Recover(uuid::Uuid),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SwatchIntent {
    Activate(SwatchActivate),
    Validation(validation::Intent),
    Expand,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwatchNode {
    pub id: Uuid,
    pub position: (f32, f32),
    pub state: NodeState,
    pub label: String,
    pub key: Option<String>,
    pub activate: Option<SwatchActivate>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwatchModel {
    pub nodes: Vec<SwatchNode>,
    pub edges: Vec<(Uuid, Uuid)>,
    pub relations: Vec<SwatchRelation>,
    pub selected: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SwatchRelation {
    pub from: Uuid,
    pub to: Uuid,
    pub kind: &'static str,
    pub label: String,
}

impl SwatchRelation {
    fn id(&self) -> String {
        format!("{}:{}:{}", self.kind, self.from, self.to)
    }
}

const RELATION_LINES: [(&str, sprigging::RelationLine); 3] = [
    ("forked-from", sprigging::RelationLine::Solid),
    ("picked-from", sprigging::RelationLine::Dashed),
    ("contains", sprigging::RelationLine::Dotted),
];

struct SwatchState {
    swatch: GraphCanvasSwatch<Uuid, NodeState>,
    activate_of: HashMap<Uuid, SwatchActivate>,
    pending: Vec<SwatchIntent>,
    viewport_w: f32,
    viewport_h: f32,
    sections: Vec<Section>,
    swatch_h: f32,
    neighborhood: Option<neighborhood::Selection>,
    link_page: Option<LinkPage>,
}

type Section = (
    &'static str,
    &'static str,
    Vec<crate::sections::SectionRow>,
);

type SwatchView = Box<dyn AnyView<SwatchState, (), GenetCtx, GenetElement>>;
type SwatchRunner = GenetAppRunner<SwatchState, fn(&SwatchState) -> SwatchView, SwatchView, ()>;

pub struct SwatchPane {
    preset: ProjectionPreset,
    sections: Vec<crate::sections::SectionProvider>,
    dom: DomHandle,
    runner: SwatchRunner,
    registry: LeafRegistry<u64>,
    rendered: RenderedLeaves,
    last_hover: Option<NodeId>,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
    neighborhood_sources: neighborhood::Sources,
    linked_rows: linked::CachedRows,
    overview: Option<overview::Overview>,
    page_rows: HashMap<
        &'static str,
        crate::sections::PageRead<Vec<crate::sections::SectionRow>>,
    >,
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[path = "swatch_view.rs"]
mod swatch_view;
use swatch_view::swatch_view;
#[path = "swatch_pane_new.rs"]
mod swatch_pane_new;
