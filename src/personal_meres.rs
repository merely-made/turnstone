//! The shared viewer is a Turnstone pane, not a replacement for the
//! current session, the community picker, or the resident graph editor.
use crate::contributed_surface::{SurfaceAdmissionError, SurfaceProvider};
use crate::panes::{PaneKindId, PaneSource, SerializedSource, SourceRef, SourceSchemaId};
use crate::shared_sessions::SharedCopies;
use crate::shell::{ShellEvent, ShellEventProxy};
use cambium::{
    DomHandle, GenetAppRunner, RetainedSurfaceSession, RunnerSurfaceSession, TitleBarSlot, button,
    el,
};
use domain_store::places::{self, Event, Location, Panel};
use pandect::SessionId;
use std::path::Path;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use surface_api::{
    ProviderId, SourceKindId, SurfaceAvailability, SurfaceDescriptor, SurfaceId, SurfaceSourceShape,
};
use uuid::Uuid;

fn viewer_declaration() -> ostiary::declaration::AppDeclaration {
    use ostiary::declaration::NamePattern;
    let mut declaration = crate::identity::app_declaration();
    // The app's general resident inspector can browse named domains. This
    // picker starts on Turnstone's own records; other owners grant a read.
    declaration
        .routes
        .retain(|route| route != &NamePattern::prefix("mere/"));
    declaration.routes.extend([
        NamePattern::exact("mere/browsing"),
        NamePattern::prefix("mere/browsing/"),
    ]);
    declaration
}

pub(crate) use crate::application::kind::personal_meres::{LABEL, PANE_KIND, SOURCE_SCHEMA};

const CSS: &str = "
.turnstone-meres { box-sizing:border-box; padding:10px; overflow:auto; color:var(--tabard-color-text, #e0e6ee); }
.turnstone-meres p { margin:4px; overflow-wrap:anywhere; }
.turnstone-meres button { padding:4px 8px; margin:3px; white-space:normal; overflow-wrap:anywhere;
 border:1px solid var(--tabard-color-text-dim, #7f91a8); border-radius:4px;
 color:inherit; background:var(--tabard-color-surface, #1c2232); }
.turnstone-meres button[aria-pressed=true] { border-color:var(--tabard-color-primary, #81b6da); }
";

fn external(payload: serde_json::Value) -> PaneSource {
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: 1,
            payload,
        },
    })
}

// The stable command has no address. Bind it in App when the pane opens.
pub(crate) fn source() -> PaneSource {
    external(serde_json::Value::Null)
}

pub(crate) fn for_session(session: SessionId, focus: Option<Uuid>) -> PaneSource {
    external(serde_json::json!((session.as_uuid(), focus)))
}

fn read_source(source: &PaneSource) -> Option<(SessionId, Option<Uuid>)> {
    let PaneSource::Fixed(SourceRef::External { schema, payload }) = source else {
        return None;
    };
    if schema != &SourceSchemaId::new(SOURCE_SCHEMA) || payload.version != 1 {
        return None;
    }
    let (id, focus): (Uuid, Option<Uuid>) = serde_json::from_value(payload.payload.clone()).ok()?;
    (!id.is_nil()).then_some((SessionId::from_uuid(id), focus))
}

pub(crate) struct Provider {
    copies: SharedCopies,
    kind: PaneKindId,
    schema: SourceSchemaId,
    descriptor: SurfaceDescriptor,
    wake: armillary::Wake,
    proxy: ShellEventProxy,
}

impl Provider {
    pub(crate) fn new(root: &Path, wake: armillary::Wake, proxy: ShellEventProxy) -> Self {
        Self {
            copies: SharedCopies::under(root),
            wake,
            proxy,
            kind: PaneKindId::new(PANE_KIND),
            schema: SourceSchemaId::new(SOURCE_SCHEMA),
            descriptor: SurfaceDescriptor {
                provider_id: ProviderId::from("turnstone"),
                surface_id: SurfaceId::from(SOURCE_SCHEMA),
                label: LABEL.into(),
                accepted_source: SurfaceSourceShape::One(SourceKindId::from(SOURCE_SCHEMA)),
            },
        }
    }
}

impl SurfaceProvider for Provider {
    fn pane_kind(&self) -> &PaneKindId {
        &self.kind
    }
    fn source_schema(&self) -> Option<&SourceSchemaId> {
        Some(&self.schema)
    }
    fn descriptor(&self) -> &SurfaceDescriptor {
        &self.descriptor
    }
    fn stylesheet(&self) -> &str {
        CSS
    }

    fn admit(
        &self,
        from: &PaneSource,
        dom: DomHandle,
    ) -> Result<Box<dyn RetainedSurfaceSession>, SurfaceAdmissionError> {
        let (session, focus) =
            read_source(from).ok_or_else(|| SurfaceAdmissionError::InvalidPayload {
                schema: self.schema.clone(),
                message: "Open Meres from a browsing session.".into(),
            })?;
        let ready = Arc::new(AtomicBool::new(false));
        let signal = ready.clone();
        let shell_wake = self.wake.clone();
        let wake: armillary::Wake = Arc::new(move || {
            signal.store(true, Ordering::Release);
            shell_wake();
        });
        let mut panel = Panel::default();
        panel.set_wake(wake.clone());
        let mut state = State {
            session,
            focus,
            ready,
            panel,
            copies: self.copies.clone(),
            proxy: self.proxy.clone(),
            message: String::new(),
            choice: None,
            listing: None,
            sessions: Vec::new(),
            #[cfg(feature = "authoring")]
            wake,
            #[cfg(feature = "authoring")]
            notebook: None,
            #[cfg(feature = "authoring")]
            notes: Notes::new(),
        };
        state.open();
        let surface = RunnerSurfaceSession::new(
            self.descriptor.clone(),
            GenetAppRunner::new(dom, view, state),
            |_: &State| SurfaceAvailability::Available,
            |_, _| {},
            |(): ()| Vec::new(),
        )
        .with_poll(|s| s.ready.load(Ordering::Acquire), State::poll);
        Ok(Box::new(surface))
    }
}

#[cfg(feature = "authoring")]
type Notes = std::collections::BTreeMap<String, String>;

struct State {
    session: SessionId,
    focus: Option<Uuid>,
    ready: Arc<AtomicBool>,
    panel: Panel,
    proxy: ShellEventProxy,
    copies: SharedCopies,
    message: String,
    choice: Option<Location>,
    listing: Option<std::sync::mpsc::Receiver<crate::shared_sessions::Listing>>,
    sessions: Vec<(SessionId, String)>,
    #[cfg(feature = "authoring")]
    wake: armillary::Wake,
    #[cfg(feature = "authoring")]
    notebook: Option<std::sync::mpsc::Receiver<Result<Notes, String>>>,
    #[cfg(feature = "authoring")]
    notes: Notes,
}

impl State {
    fn open(&mut self) {
        self.message.clear();
        // Alternate roots are isolated sessions. Opening one must not start
        // the real profile's resident or trigger its application admission.
        if std::env::var_os("TURNSTONE_ROOT").is_some() {
            self.message =
                "An isolated Turnstone profile cannot contact the personal resident.".into();
            return;
        }
        let here = match self.copies.location(self.session) {
            Ok(here) => here,
            Err(error) => {
                self.message = error;
                return;
            },
        };
        self.panel.open(
            crate::identity::CUSTODY_APP,
            viewer_declaration(),
            ostiary::app_admission::configured_app_endpoint(),
            &SharedCopies::workspace(self.session),
            here,
            self.focus.map(|id| id.to_string()),
        );
    }

    fn poll(&mut self) {
        self.ready.store(false, Ordering::Release);
        self.panel.poll();
        if let Some(waiting) = &self.listing {
            match waiting.try_recv() {
                Ok(answer) => {
                    self.listing = None;
                    self.sessions = answer.labels;
                    self.message = if self.sessions.is_empty() && answer.message.is_empty() {
                        "This Mere has no browsing sessions.".into()
                    } else {
                        answer.message
                    };
                },
                Err(std::sync::mpsc::TryRecvError::Empty) => {},
                Err(_) => {
                    self.listing = None;
                    self.message = "The browsing owner stopped.".into();
                },
            }
        }
        #[cfg(feature = "authoring")]
        if let Some(waiting) = &self.notebook {
            let result = match waiting.try_recv() {
                Ok(result) => result,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("The notebook provider stopped".into()),
            };
            self.notebook = None;
            match result {
                Ok(notes) => {
                    self.message = if notes.is_empty() {
                        "This notebook has no available notes.".into()
                    } else {
                        "Choose a note to open alongside the current drafts.".into()
                    };
                    self.notes = notes;
                },
                Err(reason) => self.message = reason,
            }
        }
    }

    fn back(&mut self) {
        self.choice = None;
        self.listing = None;
        self.sessions.clear();
        self.message.clear();
        #[cfg(feature = "authoring")]
        {
            self.notebook = None;
            self.notes.clear();
        }
    }

    fn list_sessions(&mut self, here: Location) {
        if self.choice != Some(here) || self.listing.is_some() {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let request = crate::shared_sessions::Browse {
            here,
            sender,
            ready: self.ready.clone(),
        };
        self.sessions.clear();
        if self
            .proxy
            .send_event(ShellEvent::ListSessions(self.session, request))
            .is_ok()
        {
            self.listing = Some(receiver);
            self.message = "Looking for browsing sessions…".into();
        } else {
            self.message = "The browsing owner stopped.".into();
        }
    }

    #[cfg(feature = "authoring")]
    fn list(&mut self, here: Location) {
        if self.choice != Some(here) || self.notebook.is_some() {
            return;
        }
        let wake = self.wake.clone();
        let (send, receive) = std::sync::mpsc::channel();
        self.notes.clear();
        match std::thread::Builder::new()
            .name("turnstone-notebook".into())
            .spawn(move || {
                let _ = send.send(crate::knot_authoring::list_notebook(here));
                wake();
            }) {
            Ok(_) => {
                self.notebook = Some(receive);
                self.message = "Waiting for this notebook's owner…".into();
            },
            Err(e) => self.message = e.to_string(),
        }
    }
}

fn view(state: &State) -> TitleBarSlot<State> {
    let mut body: Vec<TitleBarSlot<State>> = Vec::new();
    if let Some(here) = state.choice {
        let name = state
            .panel
            .label(here)
            .map(str::to_owned)
            .unwrap_or_else(|| here.home.0.to_string());
        body.push(Box::new(el("h2", name)));
        body.push(Box::new(el(
            "p",
            "Open here without moving the current session or its notes.",
        )));
        body.push(Box::new(button(
            "New browsing session here",
            move |s: &mut State, _| {
                if s.choice == Some(here) {
                    s.back();
                    let _ = s
                        .proxy
                        .send_event(ShellEvent::NewSessionIn(s.session, here));
                }
            },
        )));
        body.push(Box::new(button(
            "Show browsing sessions here",
            move |s: &mut State, _| {
                s.list_sessions(here);
            },
        )));
        for (id, name) in &state.sessions {
            let selected = *id;
            let label = if state.session == selected {
                format!("{name} · current")
            } else {
                name.clone()
            };
            body.push(Box::new(button(label, move |s: &mut State, _| {
                if s.choice == Some(here) && s.sessions.iter().any(|(id, _)| *id == selected) {
                    let _ = s
                        .proxy
                        .send_event(ShellEvent::OpenBoundSession(s.session, here, selected));
                }
            })));
        }
        #[cfg(feature = "authoring")]
        {
            body.push(Box::new(button(
                "Open notebook here",
                move |s: &mut State, _| s.list(here),
            )));
            for (note, title) in &state.notes {
                let address = note.clone();
                let label = if title.trim().is_empty() {
                    address.clone()
                } else {
                    title.clone()
                };
                body.push(Box::new(button(label, move |s: &mut State, _| {
                    if s.choice == Some(here) && s.notes.contains_key(&address) {
                        let _ = s
                            .proxy
                            .send_event(ShellEvent::OpenNotebookNote(s.session, address.clone()));
                    }
                })));
            }
        }
        body.push(Box::new(button("Back to Meres", |s: &mut State, _| {
            s.back()
        })));
    } else if state.panel.visible() {
        body.push(places::view(&state.panel, |s: &mut State, action| {
            if let Some(Event::Open(here)) = s.panel.act(action) {
                s.choice = Some(here);
            }
        }));
    } else {
        body.push(Box::new(button("Open Meres", |s: &mut State, _| s.open())));
    }
    if !state.message.is_empty() {
        body.push(Box::new(
            el("p", state.message.clone()).attr("role", "status"),
        ));
    }
    Box::new(el("section", body).attr("class", "turnstone-meres"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "authoring")]
    #[test]
    fn a_new_default_does_not_move_the_session_in_the_live_picker() {
        crate::shared_sessions::in_its_own_process("personal_meres::tests::viewer_child");
    }

    #[cfg(feature = "authoring")]
    #[test]
    #[ignore = "uses a synthetic resident in a disposable process"]
    fn viewer_child() {
        use domain_store::places::Action;
        use std::time::{Duration, Instant};
        let _fixture = crate::shared_sessions::selection_resident();
        let workspace = SharedCopies::workspace(SessionId::new());
        let mut panel = Panel::default();
        let open = |panel: &mut Panel, bound| {
            panel.open(
                crate::identity::CUSTODY_APP,
                viewer_declaration(),
                ostiary::app_admission::configured_app_endpoint(),
                &workspace,
                bound,
                None,
            );
        };
        let finish = |panel: &mut Panel| {
            let limit = Instant::now() + Duration::from_secs(25);
            while panel.model().busy {
                assert!(Instant::now() < limit, "{}", panel.model().notice);
                std::thread::sleep(Duration::from_millis(25));
                panel.poll();
            }
            assert!(panel.model().browsing.is_some(), "{}", panel.model().notice);
        };
        open(&mut panel, None);
        finish(&mut panel);
        let Some(Event::Open(original)) = panel.act(Action::Open) else {
            panic!(
                "The original Mere was not offered: {}",
                panel.model().notice
            );
        };
        assert!(original.is_personal());
        let _ = panel.act(Action::Name(cambium::TextInput::new("Second notebook")));
        let _ = panel.act(Action::Create);
        finish(&mut panel);
        let Some(Event::Open(second)) = panel.act(Action::Open) else {
            panic!("The new Mere was not offered: {}", panel.model().notice);
        };
        assert_eq!(second.persona, original.persona);
        assert_ne!(second.home, original.home, "{}", panel.model().notice);
        let _ = panel.act(Action::Default);
        finish(&mut panel);
        open(&mut panel, Some(original));
        finish(&mut panel);
        assert_eq!(panel.act(Action::Open), Some(Event::Open(original)));
        open(&mut panel, None);
        finish(&mut panel);
        assert_eq!(panel.act(Action::Open), Some(Event::Open(second)));
    }

    #[test]
    fn the_shared_viewer_starts_with_browsing_not_the_general_inspector() {
        let declaration = viewer_declaration();
        let reads = |route: &str| declaration.routes.iter().any(|r| r.matches(route));
        assert!(reads("reservoir"));
        assert!(reads("mere/browsing"));
        assert!(reads("mere/browsing/elsewhere"));
        assert!(!reads("mere/browsing-copy"));
        assert!(!reads("mere/notes"));
        assert!(
            crate::identity::app_declaration()
                .routes
                .iter()
                .any(|r| r.matches("mere/notes"))
        );
    }

    #[test]
    fn stable_command_has_no_address_and_open_pane_keeps_only_the_workspace_and_focus() {
        let local = SessionId::new();
        let item = Uuid::new_v4();
        assert_eq!(read_source(&source()), None);
        assert_eq!(
            read_source(&for_session(local, Some(item))),
            Some((local, Some(item)))
        );
        assert_eq!(read_source(&for_session(local, None)), Some((local, None)));
    }
}
