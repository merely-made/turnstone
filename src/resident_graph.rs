// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Native Turnstone pane for an admitted resident mere.

use std::sync::Arc;

use cambium::{
    DomHandle, GenetAppRunner, ResolvedSurfaceEvent, RetainedSurfaceSession, SurfaceEffect,
    SurfaceViewport,
};
use chirograph::PortableCardV1;
use genet_scripted_dom::NodeId;
use mere_surface_api::{
    ProviderId, SourceKindId, SurfaceAvailability, SurfaceDescriptor, SurfaceId,
    SurfaceSourceShape, SurfaceUnavailableReason,
};
use mere_view::{
    HostAction, MereView, MereViewElement, MereViewModel, MereViewRequest, MereViewState,
    NodeState, StatusNote, ViewStatus,
};
use ostiary::app_admission::AppRouteId;
use sprigging::{ColorF, LeafRegistry};

use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SourceRef, SourceSchemaId};

mod actions;
mod controls;
mod coop;
mod history;
mod kept;
mod kept_controls;
mod kept_links;
mod kept_search;
mod linked;
mod record;
mod source;
mod view;
mod viewport;
mod worker;
#[cfg(test)]
pub(crate) use linked::open_fixture_graph;
use linked::resident_route;
pub(crate) use kept_search::{KeptCopy, OpenKept};
pub(crate) use kept_links::{KIND as KEPT_LINKS_KIND, KeptLinksProvider, LABEL as KEPT_LINKS_LABEL};
pub(crate) use linked::{LinkedRoutes, Share};
#[cfg(test)]
pub(crate) use controls::{FIT, LAYOUT};
#[cfg(test)]
pub(crate) use kept_controls::{KEEP_PAGE, KEPT, REFRESH, with_kept};
pub(crate) use controls::{Submitted, fit_offered, graph_controls, submitted};
pub(crate) use record::surface_record;
use source::ResidentSource;
pub(crate) use source::{addressed, domain_of, source, source_at};

pub(crate) const ADDRESS_PREFIX: &str = "mere://resident/";
pub(crate) const PANE_KIND: &str = "turnstone.resident-graph";
pub(crate) const LABEL: &str = "Resident graph";
pub(crate) const SOURCE_SCHEMA: &str = "turnstone.resident-mere.v1";
const GRAPH_LEAF: u64 = 0x6d65_7265;
pub(crate) const CSS: &str = "
.resident-graph-toolbar { height: 32px; display: flex; flex-shrink: 0; align-items: center; gap: 4px; overflow-x: auto; }
.resident-graph-toolbar button { flex-shrink: 0; white-space: nowrap; }
.resident-graph { display: flex; flex-direction: column; color: var(--tabard-color-text, rgb(220, 226, 238)); }
.resident-graph .mere-view-bar { padding-inline: 8px; }
.resident-graph button:not(.graph-canvas-swatch-node) { color: inherit; background: var(--tabard-color-surface, rgb(28, 34, 50)); border: 1px solid var(--tabard-color-text-dim, rgb(120, 130, 150)); border-radius: 4px; padding: 3px 6px; }
.resident-graph button[aria-pressed=true]:not(.graph-canvas-swatch-node) { background: var(--tabard-color-surface-2, rgb(45, 58, 81)); border-color: var(--tabard-color-primary, rgb(116, 166, 223)); }
.resident-graph .mere-view-main > [role=status] { padding-inline: 8px; overflow-wrap: anywhere; }
.resident-graph .mere-view-session, .resident-graph .mere-view-archive { padding: 4px; }
.resident-graph .mere-view-notice { color: inherit; }
";
const RECONNECT: &str = "reconnect";

type SaveRevision = Arc<dyn Fn(PaneSource) + Send + Sync>;

pub(crate) struct ResidentGraphProvider {
    linked_routes: LinkedRoutes,
    kind: PaneKindId,
    schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
    stylesheet: String,
    wake: armillary::Wake,
    open_address: actions::OpenAddress,
    open_kept: OpenKept,
    save_revision: SaveRevision,
}

impl ResidentGraphProvider {
    pub(crate) fn new(
        wake: armillary::Wake,
        open_address: actions::OpenAddress,
        open_kept: OpenKept,
        save_revision: SaveRevision,
        linked_routes: LinkedRoutes,
    ) -> Self {
        Self {
            linked_routes,
            kind: PaneKindId::new(PANE_KIND),
            schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: SurfaceDescriptor {
                provider_id: ProviderId::from("turnstone"),
                surface_id: SurfaceId::from(SOURCE_SCHEMA),
                label: LABEL.into(),
                accepted_source: SurfaceSourceShape::One(SourceKindId::from(SOURCE_SCHEMA)),
            },
            stylesheet: format!(
                "{} {} {CSS} {} {} {} {}",
                cambium::GRAPH_CANVAS_SWATCH_CSS,
                mere_view::MERE_VIEW_CSS,
                kept::CSS,
                actions::CSS,
                crate::graph_coop::controls::CSS,
                history::CSS,
            ),
            wake,
            open_address,
            open_kept,
            save_revision,
        }
    }
}

impl SurfaceProvider for ResidentGraphProvider {
    fn pane_kind(&self) -> &PaneKindId {
        &self.kind
    }

    fn source_schema(&self) -> &SourceSchemaId {
        &self.schema
    }

    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }

    fn stylesheet(&self) -> &str {
        &self.stylesheet
    }

    fn admit(
        &self,
        source: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        let invalid = |message| SurfaceAdmissionError::InvalidPayload {
            schema: self.schema.clone(),
            message,
        };
        let PaneSource::Fixed(SourceRef::External { schema, payload }) = source else {
            return Err(invalid("The pane needs a resident mere domain.".into()));
        };
        if schema != &self.schema || payload.version != 1 {
            return Err(invalid(
                "This resident graph source version is unsupported.".into(),
            ));
        }
        let source: ResidentSource = serde_json::from_value(payload.payload.clone())
            .map_err(|error| invalid(error.to_string()))?;
        let route = resident_route(&source.domain);
        let mut state = State {
            linked_routes: self.linked_routes.clone(),
            route,
            domain: source.domain.clone(),
            target: source.target,
            saved_revision: source.revision,
            wake: self.wake.clone(),
            open_address: self.open_address.clone(),
            open_kept: self.open_kept.clone(),
            save_revision: self.save_revision.clone(),
            connection: None,
            model: MereViewModel {
                title: format!("Resident graph: {}", source.domain),
                hide_fit: true,
                ..Default::default()
            },
            view: MereViewState::default(),
            focused: None,
            record: None,
            requested: 0,
            completed: 0,
            history: history::HistoryState::default(),
            kept: kept::Panel::default(),
            actions: actions::Panel::default(),
            action_generation: uuid::Uuid::new_v4(),
            offer_generation: uuid::Uuid::new_v4(),
            layouts: Vec::new(),
            layout_epoch: uuid::Uuid::new_v4(),
            coop: coop::OwnerPanel::new(source.domain),
            size: (1, 1),
        };
        state.connect();
        Ok(Box::new(GraphSession {
            descriptor: self.descriptor.clone(),
            runner: GenetAppRunner::new(dom, view::view as fn(&State) -> GraphView, state),
            leaves: LeafRegistry::new(),
            leaf_dirty: true,
        }))
    }
}

struct State {
    linked_routes: LinkedRoutes,
    route: Result<AppRouteId, String>,
    domain: String,
    target: Option<source::Destination>,
    saved_revision: Option<scenotime::EngineRevision>,
    wake: armillary::Wake,
    open_address: actions::OpenAddress,
    open_kept: OpenKept,
    save_revision: SaveRevision,
    connection: Option<worker::Connection>,
    model: MereViewModel,
    view: MereViewState,
    focused: Option<String>,
    record: Option<PortableCardV1>,
    requested: u64,
    completed: u64,
    history: history::HistoryState,
    kept: kept::Panel,
    actions: actions::Panel,
    action_generation: uuid::Uuid,
    offer_generation: uuid::Uuid,
    /// The layouts the resident offers, kept here and published to followers
    /// (D46); the model the bar draws carries none.
    layouts: Vec<(String, String)>,
    /// Changes with each connection, so controls read before it go stale.
    layout_epoch: uuid::Uuid,
    coop: coop::OwnerPanel,
    size: (u32, u32),
}

impl State {
    fn connect(&mut self) {
        self.action_generation = uuid::Uuid::new_v4();
        self.layout_epoch = uuid::Uuid::new_v4();
        let result = self.route.clone().and_then(|route| {
            worker::Connection::start(route, self.wake.clone(), self.saved_revision.clone(), self.target.clone())
        });
        match result {
            Ok(connection) => {
                if self.saved_revision.is_none()
                    && let Ok(route) = &self.route
                {
                    self.linked_routes.register(route, &connection);
                }
                self.connection = Some(connection);
                self.history.reset();
                self.model.status = ViewStatus::Building(StatusNote {
                    message: "Opening this resident graph…".into(),
                    action: None,
                });
                self.model.notice = None;
                self.requested = 0;
                self.completed = 0;
            },
            Err(reason) => self.fail(reason),
        }
    }

    fn fail(&mut self, reason: String) {
        self.action_generation = uuid::Uuid::new_v4();
        self.layout_epoch = uuid::Uuid::new_v4();
        self.layouts.clear();
        self.connection = None;
        self.history.reset();
        self.coop.close();
        self.kept = kept::Panel::default();
        self.actions = actions::Panel::default();
        self.model.status = ViewStatus::Unavailable(StatusNote {
            message: reason,
            action: self
                .route
                .is_ok()
                .then(|| HostAction::new(RECONNECT, "Reconnect")),
        });
        self.model.notice = None;
        self.record = None;
        self.focused = None;
        self.view = MereViewState::default();
    }

    fn request(&mut self, request: MereViewRequest) {
        if matches!(&request, MereViewRequest::Host(key) if key == RECONNECT) {
            self.connect();
        } else {
            self.send(worker::Request::Graph(request));
        }
    }

    fn send(&mut self, request: worker::Request) -> bool {
        if self.requested != self.completed || matches!(self.model.status, ViewStatus::Building(_))
        {
            self.model.notice = Some("Wait for the resident's current operation.".into());
            return false;
        }
        let Some(connection) = &self.connection else {
            return false;
        };
        if connection.requests.try_send(request).is_err() {
            self.fail("The resident graph connection closed. Reconnect to continue.".into());
            return false;
        }
        self.requested += 1;
        self.model.notice = None;
        true
    }

    fn toggle_kept(&mut self) {
        if self.kept.open {
            self.kept.close();
        } else if self.send(worker::Request::Kept(kept::Request::Refresh)) {
            self.kept.open = true;
        }
    }

    fn update_model(&mut self, update: worker::Update) {
        match update {
            worker::Update::Opening => {},
            worker::Update::Failed(reason) => self.fail(reason),
            worker::Update::Read(read) => {
                self.offer_generation = read.offer_generation;
                if self.focused != read.focused
                    || self.record != read.record
                    || self.actions.offers != read.offers
                {
                    self.action_generation = uuid::Uuid::new_v4();
                }
                let attached = coop::attached(&read.model);
                let history_generation = self.history.context_generation();
                self.history.accept(read.history);
                let context_changed = self.history.context_generation() != history_generation;
                if context_changed
                    && !self.history.is_pinned()
                    && let (Ok(route), Some(connection)) = (&self.route, &self.connection)
                {
                    self.linked_routes.register(route, connection);
                }
                let scope_changed = coop::attached(&self.model) != attached || context_changed;
                if self.model.graph != read.model.graph || scope_changed {
                    self.coop.refresh(attached);
                }
                if scope_changed {
                    self.kept.reset_scope();
                    self.actions = actions::Panel::default();
                }
                let mut model = read.model;
                self.layouts = std::mem::take(&mut model.layouts);
                // Arrange presses Fit graph; the bar does not draw it.
                model.hide_fit = true;
                self.model = model;
                if self.focused != read.focused {
                    self.view.focused.clone_from(&read.focused);
                    self.actions = actions::Panel::default();
                }
                self.focused = read.focused;
                self.record = read.record;
                self.actions.offers = read.offers;
                if self.completed != read.completed
                    && let Some(reply) = read.action
                {
                    if let Some(address) = reply.address {
                        (self.open_address)(address);
                    }
                    self.actions.finish(reply.notice);
                }
                if !scope_changed
                    && self.completed != read.completed
                    && let Some(reply) = read.kept
                {
                    self.kept.apply(&reply);
                }
                self.completed = read.completed;
                self.read_keeping();
            },
        }
    }

    fn mere_view(&self) -> MereView<'_> {
        MereView {
            model: &self.model,
            state: &self.view,
            leaf_key: GRAPH_LEAF,
            width: self.size.0,
            height: self.size.1,
        }
    }
}

type GraphView = MereViewElement<State, ()>;
type Runner = GenetAppRunner<State, fn(&State) -> GraphView, GraphView, ()>;

struct GraphSession {
    descriptor: SurfaceDescriptor,
    runner: Runner,
    leaves: LeafRegistry<u64>,
    leaf_dirty: bool,
}

impl GraphSession {
    fn effects(&mut self) -> Vec<SurfaceEffect> {
        let mut effects = vec![SurfaceEffect::Redraw];
        if let Some(exit) = self.runner.take_focus_exit() {
            effects.push(SurfaceEffect::FocusExit(exit));
        }
        effects
    }
}

impl RetainedSurfaceSession for GraphSession {
    fn mere_focus(&self) -> Option<cambium::MereFocus> {
        let state = self.runner.state();
        let graph = state.saved_revision.as_ref().map(|r| r.session.clone()).or_else(|| {
            if state.connection.is_none() || !matches!(state.model.status, ViewStatus::Ready) {
                return None;
            }
            coop::attached(&state.model).map(|id| id.as_uuid().to_string())
        });
        Some(cambium::MereFocus { domain: state.domain.clone(), mere_id: state.model.mere_id.map(|id| id.to_string()), graph })
    }

    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }
    fn availability(&self) -> SurfaceAvailability {
        match &self.runner.state().model.status {
            ViewStatus::Unavailable(note) => SurfaceAvailability::Unavailable(
                SurfaceUnavailableReason::Other(note.message.clone()),
            ),
            _ => SurfaceAvailability::Available,
        }
    }
    fn published_record(&self) -> Option<cambium::SurfaceRecord> {
        let state = self.runner.state();
        Some(surface_record(
            LABEL,
            &state.model.title,
            &state.model.status,
            state.focused.as_deref(),
            state.record.as_ref(),
        ))
    }
    fn published_actions(&self) -> Option<cambium::SurfaceActions> {
        self.runner.state().published_actions()
    }
    fn submit_action(
        &mut self,
        submission: cambium::SurfaceActionSubmission,
    ) -> Result<(), String> {
        let mut result = Err("Graph unavailable.".into());
        self.runner
            .update(|state| result = state.submit_record_action(submission));
        result
    }
    fn published_controls(&self) -> Option<cambium::SurfaceControls> {
        self.runner.state().published_controls()
    }
    fn submit_control(
        &mut self,
        submission: cambium::SurfaceControlSubmission,
    ) -> Result<(), String> {
        let mut result = Err("Graph unavailable.".into());
        self.runner
            .update(|state| result = state.submit_control(submission));
        self.leaf_dirty = true;
        result
    }
    fn published_search(&self) -> Option<cambium::SurfaceSearch> {
        self.runner.state().published_search()
    }
    fn search(
        &mut self,
        query: cambium::SurfaceSearchQuery,
    ) -> Result<cambium::SurfaceSearchRows, String> {
        let mut result = Err("Graph unavailable.".into());
        self.runner.update(|state| result = state.search(query));
        result
    }
    fn activate_search_row(
        &mut self,
        activation: cambium::SurfaceSearchActivation,
    ) -> Result<(), String> {
        let mut result = Err("Graph unavailable.".into());
        self.runner
            .update(|state| result = state.activate_search_row(activation));
        result
    }
    fn dom(&self) -> DomHandle {
        self.runner.dom()
    }
    fn root(&self) -> NodeId {
        self.runner.root()
    }
    fn focus(&self) -> Option<NodeId> {
        self.runner.focus()
    }
    fn set_focus(&mut self, node: Option<NodeId>) -> Vec<SurfaceEffect> {
        self.runner.set_focus(node);
        self.effects()
    }
    fn focus_traverse(&mut self, forward: bool) -> Vec<SurfaceEffect> {
        self.runner.focus_traverse(forward);
        self.effects()
    }
    fn focusables(&self) -> Vec<NodeId> {
        self.runner.focusables()
    }
    fn pointer_capture(&self) -> Option<NodeId> {
        self.runner.pointer_capture()
    }
    fn pointer_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.pointer_target(hit)
    }
    fn hover_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.hover_target(hit)
    }
    fn wheel_target(&self, hit: NodeId) -> Option<NodeId> {
        self.runner.wheel_target(hit)
    }
    fn set_focus_exits(&mut self, exits: bool) -> bool {
        self.runner.set_focus_exits(exits);
        true
    }
    fn sync_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect> {
        self.sync_graph_viewport(viewport)
    }
    fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> Vec<SurfaceEffect> {
        match event {
            ResolvedSurfaceEvent::Click { target, event } => {
                self.runner.dispatch_click(target, event)
            },
            ResolvedSurfaceEvent::Key(event) => self.runner.dispatch_key(event),
            ResolvedSurfaceEvent::PointerDown { target, event } => {
                self.runner.dispatch_pointer_down(target, event)
            },
            ResolvedSurfaceEvent::PointerMove(event) => self.runner.dispatch_pointer_move(event),
            ResolvedSurfaceEvent::PointerUp(event) => self.runner.dispatch_pointer_up(event),
            ResolvedSurfaceEvent::Hover { target, event } => {
                self.runner.dispatch_hover(target, event)
            },
            ResolvedSurfaceEvent::Wheel { target, event } => {
                self.runner.dispatch_wheel(target, event)
            },
        };
        self.leaf_dirty = true;
        self.effects()
    }
    fn leaves(&mut self) -> Option<&mut LeafRegistry<u64>> {
        if !std::mem::take(&mut self.leaf_dirty) {
            return Some(&mut self.leaves);
        }
        let leaf = self.runner.state().mere_view().paint_leaf(node_color);
        self.leaves.insert(GRAPH_LEAF, Box::new(leaf));
        Some(&mut self.leaves)
    }
}

pub(crate) fn node_color(kind: &mere_view::MereNodeKind) -> ColorF {
    let (r, g, b) = match kind.state() {
        NodeState::Available => (0.41, 0.67, 0.86),
        NodeState::Unavailable => (0.58, 0.59, 0.63),
        NodeState::Open => (0.48, 0.78, 0.6),
        NodeState::Dirty => (0.9, 0.66, 0.34),
    };
    ColorF { r, g, b, a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{action::Action, ring::Ring};

    #[test]
    fn resident_addresses_keep_one_domain_and_require_the_host_ring() {
        assert_eq!(
            resident_route("Field_notes-2").unwrap().as_str(),
            "mere/Field_notes-2"
        );
        for domain in ["", "../notes", "notes/other", "notes?foo", "two words"] {
            assert!(resident_route(domain).is_err(), "{domain}");
        }
        assert_eq!(
            crate::ring::ring_of(&Action::OpenAddress(format!("{ADDRESS_PREFIX}notes"))),
            Ring::HostOnly
        );
    }
}
