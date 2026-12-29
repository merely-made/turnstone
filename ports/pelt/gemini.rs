//! Host-owned acquisition and typed navigation results for the Gemini builds.
//! The document engine only ever sees a response held by this host.

mod window;
mod worker;

use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Instant;

use fetch::{Change, Hop, Page, Report};
pub use fetch::{Failure, Policy};
use genet_host_api::{ResourceFetchResponse, ResourceFetcher, ResourceRequest};
use inker::routing::{ENGINE_NEMATIC_GEMTEXT, ENGINE_NEMATIC_MARKDOWN, ReaderRoute};
use inker::webcue::{self, Event, Scope, SemanticAction, Surface};
use inker::{
    EngineRoutePolicy, SessionNavigationCommand as Nav, SessionRegistry, SessionSpawnRequest,
};
use mere_document_lanes::{SmolwebSessionEngine, SmolwebTheme};
use netrender::Scene;
use pelt_core::{
    FetchOutcome, Fetched, PeltClock, PeltContent, PeltController, PeltLoadCommand, PeltRegistries,
    PeltTileRequest,
};
pub use pelt_desktop::DocumentHost;
pub use window::run;

struct Clock(Instant);
impl PeltClock for Clock {
    fn now_ms(&self) -> f64 {
        self.0.elapsed().as_secs_f64() * 1000.
    }
}

struct HeldOnly;
impl ResourceFetcher for HeldOnly {
    fn fetch(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
    fn fetch_request(&self, _: &ResourceRequest) -> Option<ResourceFetchResponse> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Loading,
    Transport(Failure),
    NoReader,
    Opened { engine: String },
    Failed(String),
    Stopped,
    RejectedCertificate,
}

/// The most recent host decision. A transport may succeed with no reader.
/// A Cue navigation is identified by its originating envelope, never its URL.
#[derive(Debug)]
pub struct Navigation {
    pub request: u64,
    pub address: String,
    pub origin: Option<(Scope, u64)>,
    pub hops: Vec<Hop>,
    pub success_code: Option<u8>,
    pub media_type: Option<String>,
    pub route: Option<ReaderRoute>,
    pub decision: Decision,
}

pub struct Browser {
    registries: PeltRegistries<Scene>,
    content: Option<PeltContent<Scene>>,
    worker: worker::Worker,
    markdown: Arc<AtomicBool>,
    navigation: Navigation,
    refused: Option<Page>,
    status: String,
    viewport: (u32, u32),
    started: Instant,
}

impl Browser {
    pub fn new(address: String, pins: PathBuf) -> Self {
        Self::with_policy(address, pins, Policy::default())
    }

    pub fn with_policy(address: String, pins: PathBuf, policy: Policy) -> Self {
        let mut sessions = SessionRegistry::new();
        sessions.register(Box::new(SmolwebSessionEngine::held(
            ENGINE_NEMATIC_GEMTEXT,
            HeldOnly,
            SmolwebTheme::System,
        )));
        #[cfg(feature = "markdown")]
        sessions.register(Box::new(SmolwebSessionEngine::held(
            ENGINE_NEMATIC_MARKDOWN,
            HeldOnly,
            SmolwebTheme::System,
        )));
        let markdown = Arc::new(AtomicBool::new(cfg!(feature = "markdown")));
        let enabled = markdown.clone();
        let registries = PeltRegistries::readers(
            sessions,
            EngineRoutePolicy::default(),
            "pelt.gemini",
            move |id| id != ENGINE_NEMATIC_MARKDOWN || enabled.load(Ordering::Acquire),
        );
        let mut host = Self {
            registries,
            content: None,
            worker: worker::Worker::new(pins, policy),
            markdown,
            navigation: Navigation {
                request: 0,
                address,
                origin: None,
                hops: vec![],
                success_code: None,
                media_type: None,
                route: None,
                decision: Decision::Loading,
            },
            refused: None,
            status: String::new(),
            viewport: (900, 640),
            started: Instant::now(),
        };
        host.begin(
            pelt_core::next_fetch_request_id(),
            host.navigation.address.clone(),
        );
        host
    }

    pub fn observation(&self) -> &Navigation {
        &self.navigation
    }

    pub fn decision(&self) -> &Decision {
        &self.navigation.decision
    }

    pub fn controller_mut(&mut self) -> Option<&mut PeltController<Scene>> {
        self.content.as_mut()?.document_mut()
    }

    /// Dispatch a retained click, then apply policy once to its dedicated event.
    /// The caller must have drained its earlier requests on this surface.
    ///
    /// # Errors
    /// Returns the surface's rejection or a protocol error for duplicate navigation.
    pub fn activate(&mut self, action: SemanticAction) -> webcue::Result<Vec<webcue::Envelope>> {
        let surface = self
            .controller_mut()
            .ok_or(webcue::Error::Stale)?
            .cue_surface_mut();
        surface.semantic_action(action)?;
        let mut events = Vec::new();
        let mut follow = None;
        while let Some(env) = surface.poll_event() {
            if let Event::NavigationRequested { address } = &env.event {
                if follow.is_some() {
                    return Err(webcue::Error::Invalid(
                        "multiple navigations for one action".into(),
                    ));
                }
                follow = Some((address.clone(), (env.scope, env.sequence)));
            }
            events.push(env);
        }
        if let Some((address, origin)) = follow {
            self.navigation(Nav::Address(address));
            self.navigation.origin = Some(origin);
        }
        Ok(events)
    }

    fn begin(&mut self, request: u64, address: String) {
        self.refused = None;
        self.navigation = Navigation {
            request,
            address,
            origin: None,
            hops: Vec::new(),
            success_code: None,
            media_type: None,
            route: None,
            decision: Decision::Loading,
        };
        self.fetch(None);
    }

    fn fetch(&mut self, change: Option<Change>) {
        let nav = &mut self.navigation;
        nav.decision = Decision::Loading;
        self.status = format!("Loading {}", nav.address);
        if !self.worker.start(nav.request, nav.address.clone(), change) {
            self.fail("Gemini worker stopped".into());
        }
    }

    fn drain_commands(&mut self) {
        let Some(content) = self.content.as_mut() else {
            return;
        };
        for command in content.take_load_commands() {
            match command {
                PeltLoadCommand::Fetch { request, url } => self.begin(request, url),
                PeltLoadCommand::Cancel { request } if request == self.navigation.request => {
                    self.worker.cancel()
                },
                _ => {},
            }
        }
    }

    fn stop(&mut self) {
        self.worker.cancel();
        if let Some(content) = self.content.as_mut() {
            content.command(Nav::Stop);
            self.drain_commands();
        }
    }

    fn fail(&mut self, message: String) {
        self.stop();
        self.status.clone_from(&message);
        self.navigation.decision = Decision::Failed(message);
    }

    fn receive(&mut self, report: Report) {
        self.navigation.hops = report.hops;
        match report.result {
            Ok(page) => self.show(page),
            Err(failure) => {
                self.status = if let Failure::Changed(change) = &failure {
                    format!(
                        "{} | Saved {} | Presented {}",
                        failure, change.pinned, change.seen
                    )
                } else {
                    self.stop();
                    failure.to_string()
                };
                self.navigation.decision = Decision::Transport(failure);
            },
        }
    }

    fn show(&mut self, page: Page) {
        let route = self
            .registries
            .reader_route(&page.address, Some(&page.mime), None);
        self.navigation.success_code = Some(page.code);
        self.navigation.media_type = Some(page.mime.clone());
        if route.selected.is_none() {
            use inker::routing::ReaderAvailability;
            let skip = route.skipped.first().map(|s| s.reason);
            let request = self.navigation.request;
            let retry = skip == Some(ReaderAvailability::Disabled)
                && self
                    .controller_mut()
                    .is_none_or(|c| c.defer_reader(request));
            if !retry {
                self.stop();
            }
            let reason = match skip {
                Some(ReaderAvailability::Disabled) => "Reader disabled",
                Some(ReaderAvailability::Absent) => "Reader absent from this build",
                _ => "Unsupported media type",
            };
            self.status = format!("{reason} | {}", page.mime);
            self.navigation.route = Some(route);
            self.navigation.decision = Decision::NoReader;
            self.refused = retry.then_some(page);
            return;
        }
        self.navigation.route = Some(route);
        match self.install(page) {
            Ok(()) => {
                let controller = self.controller().expect("installed reader");
                let engine = controller.engine_id().to_owned();
                self.status = controller.address().to_owned();
                self.navigation.decision = Decision::Opened { engine };
            },
            Err(reason) => self.fail(reason),
        }
    }

    fn install(&mut self, page: Page) -> Result<(), String> {
        let body = String::from_utf8(page.body).map_err(|_| "Invalid UTF-8 in response")?;
        if let Some(content) = self.content.as_mut()
            && content.document().and_then(PeltController::pending_request)
                == Some(self.navigation.request)
        {
            let effect = content.accept_outcome(
                FetchOutcome {
                    request: self.navigation.request,
                    url: page.address,
                    result: Ok(Fetched::text(Some(page.mime), body)),
                },
                self.started.elapsed().as_millis() as u64,
            );
            if let Some(error) = effect.error {
                return Err(error);
            }
            if !effect.navigated {
                return Err("Response was not installed".into());
            }
            return Ok(());
        }
        // The first response has no controller. Re-enabling a reader opens an
        // already held response, without starting another network operation.
        let request = SessionSpawnRequest::new(page.address)
            .with_content_type(page.mime)
            .with_body(body)
            .with_viewport(self.viewport.0, self.viewport.1);
        let id = self.navigation.request;
        if let Some(controller) = self.controller_mut() {
            let effect = controller
                .open_deferred(id, request)
                .ok_or("Expired response")?;
            if let Some(error) = effect.error {
                return Err(error);
            }
            if !effect.navigated {
                return Err("Held response was not installed".into());
            }
        } else {
            let start = self.started;
            self.content = Some(PeltContent::routed(
                self.registries.clone(),
                PeltTileRequest::from_request(request),
                Arc::new(move || Box::new(Clock(start))),
            )?);
        }
        Ok(())
    }
}
