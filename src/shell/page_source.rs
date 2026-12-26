use super::effects::{document_facts, replay_retained_page_scale};
use super::{Shell, ShellClock, routing};
use crate::content::NodeContent;
use crate::content::live_views::LiveView;
use crate::page_source::{self, Source};
use crate::reading_view::source::{CopyState, SourceCopy, SourceState};
use uuid::Uuid;

const PLAIN_TEXT_ENGINE: &str = "nematic.text";

impl Shell {
    pub(super) fn source_pin(&self, content_type: Option<&str>) -> Option<String> {
        let ruled = content_type.is_some_and(|content_type| {
            self.route_policy.rules.iter().any(|rule| {
                rule.engine_id != routing::ENGINE_LINKED_DATA_INGEST
                    && rule.matches_content_type(content_type)
            })
        });
        if ruled || !page_source::takes(content_type) {
            return None;
        }
        [page_source::ENGINE_ID, PLAIN_TEXT_ENGINE]
            .into_iter()
            .find(|engine| self.app.engine_enablement.is_enabled(engine))
            .map(str::to_owned)
    }

    fn fetch_source(&mut self, member: Uuid, address: &str) {
        let identity = self
            .app
            .gemini_identity_for(address)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "failed to project Gemini client identity");
                None
            });
        let request = fetch::next_fetch_request_id();
        let seen = self
            .app
            .content
            .source_copies
            .get(&member)
            .is_some_and(|copy| copy.address == address);
        self.pending_fetches
            .note_source(request, address, member, identity.is_some());
        self.app.content.source_copies.insert(
            member,
            SourceCopy {
                address: address.to_owned(),
                state: CopyState::Waiting,
            },
        );
        self.command_fetch(fetch::FetchCommand::Page {
            request,
            url: crate::browse::clip_file_url(address).unwrap_or_else(|| address.to_owned()),
            identity,
            visit: if seen {
                fetch::Visit::Reload
            } else {
                fetch::Visit::Return
            },
            asker: self.app.page_askers.of(member, address),
        });
    }

    pub(super) fn sync_source_view(&mut self, member: Uuid, view: Uuid, viewport: (u32, u32)) {
        let Some(address) = self.app.page_address(member).map(str::to_owned) else {
            return;
        };
        if self.app.source_state(member, &address) == SourceState::Wanted {
            self.fetch_source(member, &address);
        }
        let settings = self.app.project.source_view();
        let state = self.app.source_state(member, &address);
        let stamp = state.stamp(&address, settings);
        let held = self.app.content.live_views.get(&view);
        let built = self.content_sessions.contains_key(&view)
            || matches!(self.app.content.get(view), Some(NodeContent::Failed(_)));
        if built && held.is_some_and(|page| page.source.as_ref() == Some(&stamp)) {
            return;
        }
        let scale = held.and_then(|page| page.scale);
        let page = match state {
            SourceState::Held { document, copy } => page_source::document(
                &Source {
                    address: document.effective_url.as_deref().unwrap_or(&address),
                    content_type: document.content_type.as_deref(),
                    bytes: &document.bytes,
                    whole: document.bytes.len(),
                    fetched_at_ms: Some(document.acquired_at_ms).filter(|at| *at != 0),
                    copy,
                    encoding: None,
                },
                &settings,
            ),
            SourceState::Local => {
                let most = settings.shown_kib.saturating_mul(1024);
                match page_source::local(&address, most) {
                    Some(Ok(local)) => page_source::document(&local.source(&address), &settings),
                    Some(Err(reason)) => page_source::notice(&address, &reason),
                    None => page_source::notice(&address, "The address could not be read."),
                }
            },
            SourceState::Note(note) => page_source::notice(&address, &note),
            SourceState::Wanted => page_source::notice(&address, "Fetching the page's source."),
        };
        self.app.content.live_views.insert(
            view,
            LiveView {
                member,
                address: address.clone(),
                scale,
                source: Some(stamp),
            },
        );
        match page_source::open(&address, page, viewport) {
            Ok(session) => self.show_source(member, view, &address, viewport, session),
            Err(error) => {
                self.close_node_content(view);
                self.app.content.note_failed(view, error.to_string());
            },
        }
    }

    fn show_source(
        &mut self,
        member: Uuid,
        view: Uuid,
        address: &str,
        viewport: (u32, u32),
        session: Box<dyn inker::DocumentSession<netrender::Scene>>,
    ) {
        let mut decision = self.route_policy.route(&inker::EngineRouteRequest {
            workspace_id: inker::WorkspaceRouteId::new("turnstone"),
            view: None,
            node: None,
            address: address.to_owned(),
            content_type: None,
            pinned_engine: Some(page_source::ENGINE_ID.into()),
        });
        decision.engine_id = page_source::ENGINE_ID.into();
        let request =
            inker::SessionSpawnRequest::new(address).with_viewport(viewport.0, viewport.1);
        let mut controller = pelt_core::PeltController::from_session_shared(
            self.content_engines.clone(),
            self.pelt_surface_engines.clone(),
            pelt_core::PeltControllerConfig::from_request(page_source::ENGINE_ID, request)
                .with_host_history()
                .with_host_loading(),
            ShellClock(self.epoch),
            session,
        );
        let facts = document_facts(page_source::ENGINE_ID.into(), controller.session());
        replay_retained_page_scale(&mut self.app, view, controller.session_mut());
        self.content_sessions.insert_live_view(
            member,
            view,
            pelt_core::PeltContent::from_controller(
                controller,
                pelt_core::PeltRoute {
                    decision,
                    source: pelt_core::PeltRouteSource::UserOverride,
                    state: pelt_core::PeltRouteState::Document,
                },
            ),
        );
        self.app.content.note_live(view, Some(facts));
        self.request_redraw();
    }
}
