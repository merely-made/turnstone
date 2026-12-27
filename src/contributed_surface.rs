use std::collections::HashMap;
use std::fmt;

use cambium::{
    DomHandle, GenetAppRunner, GenetCtx, GenetElement, HoverEvent, HoverPhase, KeyEvent,
    PointerClick, PointerEvent, PointerPhase, ResolvedSurfaceEvent, RetainedSurfaceSession,
    RunnerSurfaceSession, SurfaceEffect, SurfaceViewport, View, WheelEvent, el,
};
use genet_scripted_dom::{NodeId, ScriptedDom};
use surface_api::{
    SurfaceAvailability, SurfaceDescriptor, SurfaceId, SurfaceSourceShape, SurfaceUnavailableReason,
};

use crate::panes::{PaneId, PaneKindId, PaneSource, PaneSpec, SourceRef, SourceSchemaId};
use crate::ui::{PaneScroll, RetainedLayout};

const UNAVAILABLE_SURFACE_CSS: &str = ".contributed-surface-unavailable { padding: 12px; }";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceRequest {
    #[default]
    None,
    Redraw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceAdmissionError {
    GenerationExhausted,
    ProviderNotFound {
        pane_kind: PaneKindId,
        source_schema: Option<SourceSchemaId>,
    },
    ApplicationSourceRequired,
    InvalidSource {
        expected: SourceSchemaId,
        actual: Option<SourceSchemaId>,
    },
    InvalidPayload {
        schema: SourceSchemaId,
        message: String,
    },
    Unavailable { reason: SurfaceUnavailableReason },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceRegistrationError {
    Duplicate {
        pane_kind: PaneKindId,
        surface_id: SurfaceId,
    },
    SourceShapeMismatch {
        surface_id: SurfaceId,
        declared: Option<String>,
        schema: Option<SourceSchemaId>,
    },
}

pub trait SurfaceProvider {
    fn pane_kind(&self) -> &PaneKindId;

    /// A source-free surface accepts only the fixed application source.
    fn source_schema(&self) -> Option<&SourceSchemaId>;

    fn descriptor(&self) -> &SurfaceDescriptor;

    fn stylesheet(&self) -> &str;

    fn admit(
        &self,
        source: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError>;
}

#[derive(Default)]
pub struct SurfaceProviderRegistry {
    providers: Vec<Box<dyn SurfaceProvider>>,
}

struct UnavailableSurfaceState {
    label: String,
    reason: SurfaceUnavailableReason,
}

pub struct ContributedSurfacePane {
    generation: u64,
    pane_kind: PaneKindId,
    source: PaneSource,
    dom: DomHandle,
    session: Box<dyn RetainedSurfaceSession>,
    layout: RetainedLayout,
    rendered_leaves: sprigging::RenderedLeaves,
    scroll: PaneScroll,
    stylesheet: String,
    viewport: (u32, u32, f32),
    hover: Option<NodeId>,
    mouse_gesture: Option<(NodeId, (f32, f32), bool)>,
    click_slop: f32,
}

#[derive(Default)]
pub struct ContributedSurfaceSessions {
    next_generation: u64,
    panes: HashMap<PaneId, ContributedSurfacePane>,
}

#[cfg(test)]
#[path = "contributed_surface/tests.rs"]
pub(crate) mod tests;

#[path = "contributed_surface/fresh_dom.rs"]
mod fresh_dom;
#[path = "contributed_surface/impl_fmt_display_for_surface_admission.rs"]
mod impl_fmt_display_for_surface_admission;
#[path = "contributed_surface/impl_fmt_display_for_surface_registration.rs"]
mod impl_fmt_display_for_surface_registration;
#[path = "contributed_surface/impl_std_error_error_for_surface.rs"]
mod impl_std_error_error_for_surface;
#[path = "contributed_surface/impl_std_error_error_for_surface_2.rs"]
mod impl_std_error_error_for_surface_2;
#[path = "contributed_surface/surface_provider_registry_new.rs"]
mod surface_provider_registry_new;
use fresh_dom::fresh_dom;
#[path = "contributed_surface/source_schema.rs"]
mod source_schema;
use source_schema::source_schema;
#[path = "contributed_surface/source_matches.rs"]
mod source_matches;
use source_matches::source_matches;
#[path = "contributed_surface/unavailable_surface_view.rs"]
mod unavailable_surface_view;
use unavailable_surface_view::unavailable_surface_view;
#[path = "contributed_surface/unavailable_surface_session.rs"]
mod unavailable_surface_session;
use unavailable_surface_session::unavailable_surface_session;
#[path = "contributed_surface/contributed_surface_pane_new.rs"]
mod contributed_surface_pane_new;
#[path = "contributed_surface/leaf_input.rs"]
mod leaf_input;
#[path = "contributed_surface/contributed_surface_sessions_resolve.rs"]
mod contributed_surface_sessions_resolve;
