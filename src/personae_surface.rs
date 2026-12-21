use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use cambium::{DomHandle, GenetAppRunner, RetainedSurfaceSession, el};
use dramatis_surface::Worker;
use graphshell_dramatis_pane::{Child, Pane};
use surface_api::{
    ProviderId, SourceKindId, SurfaceAvailability, SurfaceDescriptor, SurfaceId, SurfaceSourceShape,
};

use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SerializedSource, SourceRef, SourceSchemaId};

pub(crate) const PANE_KIND: &str = "turnstone.personae";
pub(crate) const LABEL: &str = "Personae";
pub(crate) const SOURCE_SCHEMA: &str = "turnstone.personae.v1";

const CSS: &str = "
.personae-surface { color: var(--tabard-color-text, #e0e6ee); }
.personae-surface .dramatis-pane .card { border-color: var(--tabard-color-text-dim, #6d7783); }
.personae-surface .dramatis-pane button { color: inherit; background: var(--tabard-color-surface, #22262c); }
.personae-surface .dramatis-pane .card button[aria-pressed=true] { background: var(--tabard-color-surface-2, #303b50); }
";

pub(crate) fn source() -> PaneSource {
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: 1,
            payload: serde_json::Value::Null,
        },
    })
}

pub(crate) struct PersonaeProvider {
    kind: PaneKindId,
    source_schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
    stylesheet: String,
    wake: armillary::Wake,
}

impl PersonaeProvider {
    pub(crate) fn new(wake: armillary::Wake) -> Self {
        Self {
            kind: PaneKindId::new(PANE_KIND),
            source_schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: SurfaceDescriptor {
                provider_id: ProviderId::from("turnstone"),
                surface_id: SurfaceId::from(SOURCE_SCHEMA),
                label: LABEL.into(),
                accepted_source: SurfaceSourceShape::One(SourceKindId::from(SOURCE_SCHEMA)),
            },
            stylesheet: format!("{} {CSS}", graphshell_dramatis_pane::SHEET),
            wake,
        }
    }
}

impl SurfaceProvider for PersonaeProvider {
    fn pane_kind(&self) -> &PaneKindId {
        &self.kind
    }
    fn source_schema(&self) -> &SourceSchemaId {
        &self.source_schema
    }
    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }
    fn stylesheet(&self) -> &str {
        &self.stylesheet
    }

    fn admit(
        &self,
        requested: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        if requested != &source() {
            return Err(SurfaceAdmissionError::InvalidPayload {
                schema: self.source_schema.clone(),
                message: "Personae opens the configured Djinn profile.".into(),
            });
        }
        let dirty = Arc::new(AtomicBool::new(false));
        let wake = self.wake.clone();
        let changed = Arc::clone(&dirty);
        let worker = Worker::spawn(
            dramatis_surface::endpoint(),
            Arc::new(move || {
                changed.store(true, Ordering::Release);
                wake();
            }),
        );
        let state = Pane::new(worker);
        Ok(Box::new(
            cambium::RunnerSurfaceSession::new(
                self.descriptor.clone(),
                GenetAppRunner::new(dom, view as fn(&State) -> Child<State>, state),
                |_| SurfaceAvailability::Available,
                |_, _| {},
                |()| Vec::new(),
            )
            .with_refresh(move |runner, _| {
                if !dirty.swap(false, Ordering::AcqRel) {
                    return false;
                }
                runner.update(State::refresh);
                true
            }),
        ))
    }
}

type State = Pane<Worker>;

fn view(pane: &State) -> Child<State> {
    Box::new(
        el(
            "div",
            graphshell_dramatis_pane::view(pane, |pane: &mut State| pane),
        )
        .attr("class", "personae-surface"),
    )
}
