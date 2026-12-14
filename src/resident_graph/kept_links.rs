// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! `Kept links`: a Utility Drawer tab that follows links through the pages a
//! resident graph has kept (synthesis plan D59). It opens the graph's route
//! on a connection of its own, reads the kept pages once and again when
//! asked, and draws only the link-following view. The palette's `Follow kept
//! links` opens it for the resident graph in focus.

use std::sync::Arc;
use std::time::Duration;

use cambium::{
    DomHandle, GenetAppRunner, ResolvedSurfaceEvent, RetainedSurfaceSession, SurfaceEffect,
    SurfaceViewport, button, el, lens,
};
use chirograph::{
    CapabilityProfile, CarrierRequestBody, CarrierResponseBody, PresentationCapability,
    ProjectionSession, ProtocolVersion, SessionOpen,
};
use genet_scripted_dom::NodeId;
use graphshell_door::projection::AppBrokerClient;
use graphshell_host::goal_surface::{self, GoalSurface};
use mere_overmap::wire::MERE_GRAPH;
use mere_surface_api::{
    ProviderId, SourceKindId, SurfaceAvailability, SurfaceDescriptor, SurfaceId,
    SurfaceSourceShape, SurfaceUnavailableReason,
};
use mere_view::MereViewElement;
use ostiary::app_admission::{AppId, AppRouteId};
use tokio::sync::{mpsc, watch};

use super::source::ResidentSource;
use super::{SOURCE_SCHEMA, kept, resident_route, worker};
use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SourceRef, SourceSchemaId};

pub(crate) const KIND: &str = "turnstone.kept-links";
pub(crate) const LABEL: &str = "Kept links";
const SURFACE: &str = "turnstone.kept-links.v1";
const DEADLINE: Duration = Duration::from_secs(15);

const CSS: &str = "
.kept-links { box-sizing: border-box; padding: 8px; color: var(--tabard-color-text, rgb(220, 226, 238)); }
.kept-links h2, .kept-links h3, .kept-links p { margin: 4px 0; }
.kept-links label, .kept-links li { display: block; margin: 6px 0; }
.kept-links p, .kept-links pre { overflow-wrap: anywhere; white-space: pre-wrap; }
.kept-links ul { padding-left: 0; }
.kept-links button { color: inherit; background: var(--tabard-color-surface, rgb(28, 34, 50)); border: 1px solid var(--tabard-color-text-dim, rgb(120, 130, 150)); border-radius: 4px; padding: 3px 6px; }
.kept-links .goal-input { min-width: 0; max-width: 100%; box-sizing: border-box; background: var(--tabard-color-surface, rgb(28, 34, 50)); color: inherit; }
.kept-links .goal-cite { background: var(--tabard-color-surface, rgb(28, 34, 50)); }
.kept-links .goal-meta { color: inherit; }
.kept-links .goal-notice, .kept-links .goal-step-failed { color: var(--tabard-color-text, rgb(220, 226, 238)); }
";

#[derive(Clone)]
enum Update {
    Opening,
    Failed(String),
    Read(Arc<kept::Reply>),
}

struct Connection {
    requests: mpsc::Sender<()>,
    updates: watch::Receiver<Update>,
}

impl Connection {
    fn start(route: AppRouteId, wake: armillary::Wake) -> Result<Self, String> {
        let (requests, incoming) = mpsc::channel(1);
        let (outgoing, updates) = watch::channel(Update::Opening);
        std::thread::Builder::new()
            .name("turnstone-kept-links".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| error.to_string())
                    .and_then(|runtime| runtime.block_on(run(&route, incoming, &outgoing, &wake)));
                if let Err(reason) = result
                    && outgoing
                        .send(Update::Failed(format!("{route}: {reason}")))
                        .is_ok()
                {
                    wake();
                }
            })
            .map_err(|error| format!("Could not start the kept links reader: {error}"))?;
        Ok(Self { requests, updates })
    }
}

/// Open the route and find the graph projection on it, inside the deadline.
/// Shared with the one-shot kept copy reader (D61).
pub(super) async fn open_graph(
    route: &AppRouteId,
) -> Result<(AppBrokerClient, Option<ProjectionSession>), String> {
    let opened = async {
        let mut client = AppBrokerClient::open_declared_route(
            AppId::new(crate::identity::CUSTODY_APP),
            route.clone(),
            crate::identity::app_declaration(),
        )
        .await
        .map_err(worker::open_error)?;
        let reply = client
            .request_body(CarrierRequestBody::Open(Box::new(SessionOpen {
                version: ProtocolVersion::V1,
                capabilities: CapabilityProfile::new([PresentationCapability::PortableCard]),
            })))
            .await
            .map_err(|error| error.to_string())?;
        let CarrierResponseBody::Opened(opened) = reply else {
            return Err("The resident did not open the graph route.".to_owned());
        };
        let graph = opened
            .descriptor
            .projections
            .iter()
            .map(|offer| &offer.request.session)
            .find(|session| session.0 == MERE_GRAPH)
            .cloned();
        Ok::<_, String>((client, graph))
    };
    tokio::time::timeout(DEADLINE, opened)
        .await
        .map_err(|_| "Opening the resident graph timed out.".to_owned())?
}

/// Read the kept pages once, inside the deadline.
pub(super) async fn read_pages(
    client: &mut AppBrokerClient,
    graph: Option<&ProjectionSession>,
) -> Result<kept::Reply, String> {
    tokio::time::timeout(DEADLINE, kept::run(client, graph, kept::Request::Read))
        .await
        .map_err(|_| "The kept-page request timed out.".to_owned())
}

/// Close the connection, inside the deadline.
pub(super) async fn close(client: AppBrokerClient) {
    let _ = tokio::time::timeout(DEADLINE, client.close()).await;
}

/// Open the route, then read the kept pages now and once more for each
/// request, until the pane lets go of the connection.
async fn run(
    route: &AppRouteId,
    mut incoming: mpsc::Receiver<()>,
    outgoing: &watch::Sender<Update>,
    wake: &armillary::Wake,
) -> Result<(), String> {
    let (client, graph) = tokio::select! {
        _ = outgoing.closed() => return Ok(()),
        result = open_graph(route) => result?,
    };
    let mut client = client;
    loop {
        let reply = tokio::select! {
            _ = outgoing.closed() => return Ok(()),
            result = read_pages(&mut client, graph.as_ref()) => result?,
        };
        if outgoing.send(Update::Read(Arc::new(reply))).is_err() {
            break;
        }
        wake();
        if incoming.recv().await.is_none() {
            break;
        }
    }
    close(client).await;
    Ok(())
}

struct Links {
    connection: Option<Connection>,
    surface: Option<GoalSurface>,
    notice: String,
    waiting: bool,
    failure: Option<String>,
}

type LinksView = MereViewElement<Links, ()>;
type Runner = GenetAppRunner<Links, fn(&Links) -> LinksView, LinksView, ()>;

impl Links {
    fn new(connection: Result<Connection, String>) -> Self {
        let (connection, failure) = match connection {
            Ok(connection) => (Some(connection), None),
            Err(reason) => (None, Some(reason)),
        };
        Self {
            connection,
            surface: None,
            notice: String::new(),
            waiting: failure.is_none(),
            failure,
        }
    }

    fn refresh(&mut self) {
        if !self.waiting
            && let Some(connection) = &self.connection
            && connection.requests.try_send(()).is_ok()
        {
            self.waiting = true;
        }
    }

    fn update(&mut self, update: Update) {
        match update {
            Update::Opening => {},
            Update::Failed(reason) => {
                self.connection = None;
                self.surface = None;
                self.waiting = false;
                self.failure = Some(reason);
            },
            Update::Read(reply) => {
                self.waiting = false;
                self.notice = reply.message().unwrap_or_default();
                match reply.pages() {
                    Ok(Some(pages)) => kept::replace_surface(&mut self.surface, pages),
                    _ => self.surface = None,
                }
            },
        }
    }

    fn status(&self) -> String {
        match (&self.failure, self.waiting) {
            (Some(reason), _) => reason.clone(),
            (None, true) => "Reading kept pages…".into(),
            (None, false) => self.notice.clone(),
        }
    }
}

fn view(links: &Links) -> LinksView {
    let traversal: Option<LinksView> = links.surface.is_some().then(|| {
        Box::new(lens(
            |surface: &mut GoalSurface| goal_surface::view(surface),
            |links: &mut Links| links.surface.as_mut().expect("visible kept traversal"),
        )) as LinksView
    });
    Box::new(
        el::<_, Links, ()>(
            "div",
            (
                button("Refresh kept pages", |links: &mut Links, _| links.refresh()),
                el("p", links.status())
                    .attr("role", "status")
                    .attr("aria-label", "Kept links status"),
                traversal,
            ),
        )
        .attr("class", "kept-links"),
    )
}

pub(crate) struct KeptLinksProvider {
    kind: PaneKindId,
    schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
    stylesheet: String,
    wake: armillary::Wake,
}

impl KeptLinksProvider {
    pub(crate) fn new(wake: armillary::Wake) -> Self {
        Self {
            kind: PaneKindId::new(KIND),
            schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: SurfaceDescriptor {
                provider_id: ProviderId::from("turnstone"),
                surface_id: SurfaceId::from(SURFACE),
                label: LABEL.into(),
                accepted_source: SurfaceSourceShape::One(SourceKindId::from(SOURCE_SCHEMA)),
            },
            stylesheet: format!("{} {CSS}", goal_surface::CSS),
            wake,
        }
    }
}

impl SurfaceProvider for KeptLinksProvider {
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
        let connection = resident_route(&source.domain)
            .and_then(|route| Connection::start(route, self.wake.clone()));
        Ok(Box::new(Session {
            descriptor: self.descriptor.clone(),
            runner: GenetAppRunner::new(
                dom,
                view as fn(&Links) -> LinksView,
                Links::new(connection),
            ),
        }))
    }
}

struct Session {
    descriptor: SurfaceDescriptor,
    runner: Runner,
}

impl Session {
    fn effects(&mut self) -> Vec<SurfaceEffect> {
        let mut effects = vec![SurfaceEffect::Redraw];
        if let Some(exit) = self.runner.take_focus_exit() {
            effects.push(SurfaceEffect::FocusExit(exit));
        }
        effects
    }
}

impl RetainedSurfaceSession for Session {
    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }
    fn availability(&self) -> SurfaceAvailability {
        match &self.runner.state().failure {
            Some(reason) => {
                SurfaceAvailability::Unavailable(SurfaceUnavailableReason::Other(reason.clone()))
            },
            None => SurfaceAvailability::Available,
        }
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
    fn sync_viewport(&mut self, _: SurfaceViewport) -> Vec<SurfaceEffect> {
        let changed = self
            .runner
            .state()
            .connection
            .as_ref()
            .is_some_and(|connection| !matches!(connection.updates.has_changed(), Ok(false)));
        if !changed {
            return Vec::new();
        }
        self.runner.update(|links| {
            let update = links
                .connection
                .as_mut()
                .map(|connection| connection.updates.borrow_and_update().clone());
            if let Some(update) = update {
                links.update(update);
            }
        });
        self.effects()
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
        self.effects()
    }
}

#[cfg(test)]
#[path = "kept_links_tests.rs"]
mod tests;
