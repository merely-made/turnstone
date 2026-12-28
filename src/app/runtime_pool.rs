use std::collections::HashMap;
use std::ops::{Deref, DerefMut};

use cartography::canvas::{
    Canvas, OverlayRefusal, PhysicsChoice, PhysicsDepthSource, PhysicsKindSource, PhysicsLaw,
    PhysicsMassSource, PhysicsOverlay, Viewport,
};
use incipit::forme::FormeRef;
use platen::Workbench;

use crate::panes::{GraphId, PaneId, SessionId};

pub struct GraphRuntime {
    pub(crate) instance: uuid::Uuid,
    pub graph: GraphId,
    pub session: Option<SessionId>,
    pub canvas: Canvas,
    pub(crate) subgraphs: crate::roster_view::SubgraphIndex,
    pub(crate) scene_save_pending: bool,
    pub(crate) scene_restore_pending: bool,
    pub(crate) scene_transition:
        Option<cartography::canvas::physics_controls::ArrangementTransition>,
    pub(crate) physics_status: Option<String>,
    pub(crate) view: crate::scene_state::ViewState,
    pub(crate) settled: Option<Settled>,
    origin: Option<crate::host_journal::RuntimeOrigin>,
    pub(crate) persistence:
        crate::session_persistence::SessionPersistence<pandect::graph_placement::PlacementProfile>,
}

pub struct GraphRuntimePool {
    runtimes: HashMap<GraphId, GraphRuntime>,
    active: GraphId,
    display_rate: Option<Option<u32>>,
    #[cfg(feature = "canvas-gpu")]
    physics_device: Option<cartography::canvas::PhysicsDevice>,
    #[cfg(feature = "canvas-gpu-nodes")]
    node_device: Option<cartography::canvas::GpuNodeDevice>,
    journal: crate::host_journal::SharedJournal,
}

#[derive(Default)]
pub struct GraphPaneViews {
    pub(crate) parts: crate::document_parts::Views,
    owners: HashMap<PaneId, GraphId>,
    pending_fits: std::collections::HashSet<PaneId>,
    detail: HashMap<PaneId, bool>,
    scopes: HashMap<PaneId, Option<Vec<uuid::Uuid>>>,
    neighborhoods: HashMap<PaneId, uuid::Uuid>,
    forme_regions: HashMap<PaneId, cartography::canvas::FormeRegion>,
    forme_scopes: HashMap<PaneId, uuid::Uuid>,
    viewports: HashMap<PaneId, Viewport>,
    selections: HashMap<PaneId, Vec<uuid::Uuid>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FormeRuntimeKey {
    pub graph: GraphId,
    pub forme: FormeRef,
}

#[derive(Debug)]
pub struct FormeRuntime {
    pub key: FormeRuntimeKey,
    pub workbench: Workbench,
}

#[derive(Default)]
pub struct FormeRuntimePool {
    runtimes: HashMap<FormeRuntimeKey, FormeRuntime>,
}

#[cfg(test)]
#[path = "runtime_pool/tests.rs"]
mod tests;

#[path = "runtime_pool/forme_runtime_pool_get_or_create.rs"]
mod forme_runtime_pool_get_or_create;
#[path = "runtime_pool/graph_pane_views_forme_region.rs"]
mod graph_pane_views_forme_region;
#[path = "runtime_pool/graph_runtime_origin.rs"]
mod graph_runtime_origin;
#[path = "runtime_pool/graph_runtime_pool_new.rs"]
mod graph_runtime_pool_new;
#[path = "runtime_pool/graph_runtime_pool_physics.rs"]
mod graph_runtime_pool_physics;
#[path = "runtime_pool/impl_deref_for_graph_runtime_pool.rs"]
mod impl_deref_for_graph_runtime_pool;
#[path = "runtime_pool/impl_deref_mut_for_graph_runtime.rs"]
mod impl_deref_mut_for_graph_runtime;
#[path = "runtime_pool/settled.rs"]
mod settled;
pub(crate) use settled::{Settled, pages_since};
