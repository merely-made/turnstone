//! One portable session per pane. The host keeps only weak access to the
//! mounted app, so renderer eviction releases its voices synchronously.
mod projects;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use audio_runtime::Health;
use cambium::{DomHandle, RetainedSurfaceSession};
use genet_scripted_dom::ScriptedDom;
use hocket_app::{
    HocketApp, RecorderMount, Services,
    surface_api::{self as recorder, Handle, Host},
};
use hocket_engine::EngineAudio;
use surface_api::{SurfaceDescriptor, SurfaceUnavailableReason};

use crate::audio::OutputGraph;
use crate::contributed_surface::{ContributedSurfacePane, SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SourceSchemaId, kind};
use projects::Projects;

struct Mounted {
    dom: Weak<RefCell<ScriptedDom>>,
    host: Host<EngineAudio>,
    projects: Option<Projects>,
}

struct State {
    graph: OutputGraph,
    kind: PaneKindId,
    descriptor: SurfaceDescriptor,
    stylesheet: String,
    wake: armillary::Wake,
    next: Cell<u64>,
    mounts: RefCell<Vec<Mounted>>,
}

#[derive(Clone)]
pub(crate) struct Recorders(Rc<State>);

impl Recorders {
    pub(crate) fn new(graph: OutputGraph, wake: armillary::Wake) -> Self {
        Self(Rc::new(State {
            graph,
            kind: PaneKindId::new(kind::HOCKET),
            descriptor: recorder::descriptor(),
            stylesheet: recorder::stylesheet(),
            wake,
            next: Cell::new(0),
            mounts: Default::default(),
        }))
    }

    pub(crate) fn active(&self) -> bool {
        !self.0.mounts.borrow().is_empty()
    }

    pub(crate) fn request_close(&self, pane: &ContributedSurfacePane) -> bool {
        if pane.descriptor() != &self.0.descriptor {
            return true;
        }
        let dom = Rc::downgrade(&pane.session().dom());
        self.0
            .mounts
            .borrow()
            .iter()
            .find(|mount| mount.dom.ptr_eq(&dom))
            .is_none_or(|mount| mount.host.request_close())
    }

    pub(crate) fn tick(&self, health: Option<&Health>, now_ms: u64, delta: f32) {
        self.0.mounts.borrow_mut().retain(|mount| {
            if let Some(health) = health {
                mount.host.service_audio(|audio, _| audio.tick(health));
            }
            mount.host.tick(now_ms, delta)
        });
    }

    pub(crate) fn poll_projects(&self) {
        for mount in self.0.mounts.borrow_mut().iter_mut() {
            if let Some(projects) = &mut mount.projects {
                projects.poll(&mount.host);
            }
            for request in mount.host.drain_requests() {
                let jobs = mount
                    .projects
                    .get_or_insert_with(|| Projects::new(self.0.wake.clone()));
                jobs.submit(&mount.host, request);
            }
        }
    }
}

impl SurfaceProvider for Recorders {
    fn pane_kind(&self) -> &PaneKindId {
        &self.0.kind
    }

    fn source_schema(&self) -> Option<&SourceSchemaId> {
        None
    }

    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.0.descriptor
    }

    fn stylesheet(&self) -> &str {
        &self.0.stylesheet
    }

    fn admit(
        &self,
        _source: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        let id = self
            .0
            .next
            .get()
            .checked_add(1)
            .ok_or(SurfaceAdmissionError::GenerationExhausted)?;
        let output = self
            .0
            .graph
            .open()
            .map_err(|message| SurfaceAdmissionError::Unavailable {
                reason: SurfaceUnavailableReason::Other(message),
            })?;
        let mut app = HocketApp::new(
            RecorderMount::new(id),
            Services {
                packs: true,
                mix_export: true,
                ..Services::files()
            },
        );
        app.recorder.click = false;
        let handle = Handle::new(app, EngineAudio::borrowed(&output));
        self.0.next.set(id);
        self.0.mounts.borrow_mut().push(Mounted {
            dom: Rc::downgrade(&dom),
            host: handle.host(),
            projects: None,
        });
        Ok(recorder::session(dom, handle))
    }
}
