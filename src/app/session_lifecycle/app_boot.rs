use super::*;

impl App {
    pub fn boot(address: Option<&str>) -> (Self, Vec<Effect>) {
        let project =
            crate::application::Application::stock().expect("invalid Turnstone application");
        Self::boot_selected(project, address, false)
    }

    pub(crate) fn boot_selected(
        mut project: crate::application::Application,
        address: Option<&str>,
        fresh: bool,
    ) -> (Self, Vec<Effect>) {
        let data_root = session::default_turnstone_root();
        let _ = std::fs::create_dir_all(&data_root);
        if let Some(error) = session::app_local_identity_refusal(&data_root) {
            tracing::warn!(%error, "app-local identity refused");
            eprintln!("[turnstone] {error}");
        }

        project.restore_profile_minimums(&data_root);
        let journal = crate::host_journal::shared_journal();

        kernel::graph::set_captured_delta_hook(None);
        let mut sessions = session::load_manifests(&data_root);
        let flat_refusal = session::flat_layout_refusal(&data_root);
        let (session_id, minted) = match session::pick_session(&data_root, &sessions) {
            Some(id) => (id, false),
            None => (Self::mint_session(&data_root, &mut sessions), true),
        };
        let initial_graph = sessions
            .get(session_id)
            .map(|manifest| manifest.root_graph_id)
            .unwrap_or_else(GraphId::nil);
        let identity: Option<std::sync::Arc<crate::identity::RootIdentity>> = None;
        let root = identity
            .as_deref()
            .map(|identity| identity::IdentityProvider::master_public_key(identity).to_bytes());
        let gemini_identities = crate::gemini_identity::GeminiIdentityBindings::load(&data_root);
        let packs = Some(std::sync::Arc::new(crate::command_packs::open(&data_root)));
        let mods = Some(std::sync::Arc::new(
            crate::mod_projects::ModProjectHost::open(&data_root),
        ));
        let mut app = Self {
            project,
            watches: servitor::WatchTable::new(),
            app_watches: servitor::WatchTable::new(),
            events_seen: 0,
            events_base: 0,
            draining: false,
            time_watches: servitor::TimeWatchTable::new(),
            deadbands: servitor::DeadbandTable::new(),
            now_ms: None,
            behavior_cursor: 0,
            cascade_budget: servitor::cascade::CascadeBudget::DEFAULT.rounds(),
            graph_runtimes: super::super::GraphRuntimePool::with_journal(
                initial_graph,
                Some(session_id),
                Canvas::new(),
                journal.clone(),
            ),
            graph_views: super::super::GraphPaneViews::default(),
            forme_runtimes: super::super::FormeRuntimePool::default(),
            pane_context: crate::panes::ContextIndex::default(),
            omnibar: OmnibarState::default(),
            history_page: Default::default(),
            sheet: None,
            shared_difference: None,
            communities: Vec::new(),
            community_news: Vec::new(),
            reading: Default::default(),
            command_choices: cambium::CommandChoices::default(),
            document_find: crate::document_find::DocumentFindState::default(),
            user_agent_decision: crate::user_agent_decision::UserAgentDecisionState::default(),
            frame_timings: crate::frame_timing::FrameTimings::default(),
            map_theme: Default::default(),
            diagnostic_inspection: None,
            shell: crate::shell_services::ShellServices::default(),
            personal: crate::controls::personal::Personal::open(&data_root),
            data_root,
            sessions,
            session_id,
            content: ContentStates::default(),
            source_captures: Default::default(),
            source_capture_generation: uuid::Uuid::new_v4(),
            identity_inspections: Default::default(),
            saved_sources: Default::default(),
            research: Default::default(),
            document_versions: Default::default(),
            research_search: Default::default(),
            saved_readers: Default::default(),
            research_clip_readers: Default::default(),
            engine_inventory: Vec::new(),
            engine_enablement: Default::default(),
            packs,
            mods,
            feeds: crate::feed::FeedSubscriptions::default(),
            redshank: crate::redshank_host::RedshankHost::default(),
            redshank_members: std::collections::BTreeMap::new(),
            place: crate::place::PlaceState::default(),
            pending_place_artifact: None,
            next_place_generation: 0,
            next_place_request: 0,
            catalogue_open: None,
            next_smolweb_submission: 0,
            active_smolweb_submission: None,
            micron_submission_sources: std::collections::HashMap::new(),
            focus: FocusTarget::Graph(crate::panes::PaneId(0)),
            link_preview: None,
            page_askers: Default::default(),
            page_windows: Default::default(),
            zoom_follow: Default::default(),
            page_media_status: None,
            frisket: FrisketLayout::default(),
            history: backstep::nav::History::new(String::new()),
            active_pane: None,
            browser: crate::session::browser_node_state::BrowserNodeStates::new(),
            filter: Default::default(),
            filter_lists: Default::default(),
            network: Default::default(),
            physics_refusal: None,
            maximized: None,
            window_count: 1,
            viewport: super::super::DEFAULT_VIEWPORT,
            lenses: Vec::new(),
            primary_blueprint: None,
            lens_blueprints: Vec::new(),
            roster_tab: 0,
            removed: Vec::new(),
            removed_in: None,
            trash: Vec::new(),
            recall: Vec::new(),
            recall_query: String::new(),
            page_search: Default::default(),
            pending_install: None,
            denizens: root.map_or_else(
                crate::denizen::Denizens::pending,
                crate::denizen::Denizens::new,
            ),
            resident_runs: crate::resident_runs::ResidentRuns::default(),
            resident_changes: None,
            resident_run_error: None,
            resident_run_effect_policy: crate::resident_runs::ExternalEffectPolicy::default(),
            resident_run_limits: servitor::RunLimits {
                decisions: crate::denizen::RUN_BUDGET as u64,
                tool_calls: 0,
                tokens: 0,
                elapsed_ms: 30_000,
                consecutive_failures: 1,
            },
            resident_run_storage_limits: crate::resident_runs::StorageLimits::default(),
            gemini_identities,
            identity,
            journal,
            behavior_binding: None,
            behavior_refusal: None,
            next_pane_id: 1,
            section_reveal: None,
            shown_site: None,
            events: Vec::new(),
            knot_documents: Vec::new(),
        };
        if app.identity.is_none() {
            app.events.push(AppEvent::ProfileIdentityPending);
        }
        if let Some(error) = flat_refusal {
            tracing::warn!(%error, "session at the data root refused");
            app.events.push(AppEvent::SessionLoadRefused { error });
        }
        let mut effects = app.adopt_session(session_id);
        let read_first = fresh
            && minted
            && !app.session_load_refused()
            && app.project.root() == crate::application::kind::WORKBENCH;
        if read_first {
            app.install_reading_layout();
        }
        if !app.session_load_refused()
            && let Some(url) = address
        {
            app.apply_launch_address(url, &mut effects);
            if read_first && let Some((_, node)) = app.graph_runtimes.graph().get_node_by_url(url) {
                let member = node.id;
                effects.extend(app.read_member_in_graph(app.graph_runtimes.active_graph(), member));
            }
        } else if !app.session_load_refused()
            && minted
            && app.graph_runtimes.graph().nodes().count() == 0
        {
            tracing::info!("no session graph; starting on the sample graph");
            app.graph_runtimes
                .replace_active_canvas(Canvas::with_sample_graph());
            if let Err(error) = app.bind_behavior_journal() {
                app.refuse_behavior(error);
            }
            app.omnibar.open = true;
            let context = app.fallback_shell_context();
            app.shell.begin_omnibar(context);
            app.focus = FocusTarget::Chrome;
            app.recompute_omnibar_suggestions();
        }
        (app, effects)
    }

    fn install_reading_layout(&mut self) {
        self.frisket =
            FrisketLayout::for_root(self.project.root(), self.graph_runtimes.active_graph());
        self.index_pane_spaces();
        self.next_pane_id = self
            .frisket
            .iter_leaves()
            .map(|(pane, _, _)| pane.0)
            .max()
            .unwrap_or(0)
            + 1;
        self.active_pane = self
            .frisket
            .iter_leaves()
            .find_map(|(id, content, _)| matches!(content, PaneContent::Workbench).then_some(id));
        if let Some(pane) = self.active_pane {
            self.focus = FocusTarget::Pane(pane);
        }
    }

    pub(in super::super) fn apply_launch_address(&mut self, url: &str, effects: &mut Vec<Effect>) {
        if let Some(recording) = crate::shell::practice_audio::normalize_recording_path(url) {
            effects.extend(self.open_address(recording));
            return;
        }
        if let Some(domain) = url.strip_prefix(crate::resident_graph::ADDRESS_PREFIX) {
            effects.extend(self.open_resident_graph(domain));
            return;
        }
        let pane = self.default_graph_pane();
        let key = self
            .with_graph_pane(pane, |canvas| canvas.visit(url))
            .expect("the default graph pane must resolve during boot");
        if crate::browse::is_fetchable(url)
            && let Some(node) = self.graph_runtimes.graph().get_node(key).map(|n| n.id)
        {
            let visit = fetch::Visit::Open;
            let fetch = self.fetch_page_effect(node, url.to_string(), url.to_string(), visit);
            if let Some(index) = effects.iter().position(|effect| {
                matches!(effect, Effect::SpawnContent { node: actual, url: actual_url }
                    if *actual == node && actual_url == url)
            }) {
                effects.insert(index, fetch);
            } else {
                effects.push(fetch);
            }
        }
    }

    pub(in super::super) fn mint_session(
        data_root: &std::path::Path,
        sessions: &mut crate::session::manifest_store::ManifestStore,
    ) -> crate::panes::SessionId {
        let id = crate::panes::SessionId::new();
        Self::create_browsing_session(data_root, sessions, id);
        id
    }

    fn create_browsing_session(
        data_root: &std::path::Path,
        sessions: &mut crate::session::manifest_store::ManifestStore,
        id: crate::panes::SessionId,
    ) {
        let mut manifest = pandect::GraphSessionManifest::new(id, GraphId::new());
        manifest.storage_path = Some(session::session_dir(data_root, id));
        sessions.insert(manifest);
        if let Err(err) = sessions.flush_dirty() {
            tracing::warn!(%err, "failed to write the new session's manifest");
        }
        share_from_now(data_root, id);
    }

    pub(crate) fn new_browsing_session_in(
        &mut self,
        here: domain_store::choices::Location,
    ) -> Vec<Effect> {
        let id = crate::panes::SessionId::new();
        if let Err(target) =
            crate::shared_sessions::SharedCopies::under(&self.data_root).bind(id, here)
        {
            self.note(crate::observe::AppEvent::InteractionMissed {
                what: "new-session-in-mere",
                target,
            });
            return vec![Effect::Redraw];
        }
        Self::create_browsing_session(&self.data_root, &mut self.sessions, id);
        self.enter_scope_session(id);
        vec![Effect::SwitchSession { id }]
    }

    pub fn session_dir(&self) -> PathBuf {
        session::session_dir(&self.data_root, self.session_id)
    }

    pub fn apply_trash(&mut self, closing: crate::panes::SessionId) -> bool {
        let graph = self.sessions.get(closing).map(|m| m.root_graph_id);
        match self.sessions.move_to_trash(closing) {
            Ok(true) => {
                if let Some(runtime) = graph.and_then(|id| self.graph_runtimes.get_mut(id))
                    && runtime.session == Some(closing)
                {
                    runtime.persistence = crate::session_persistence::SessionPersistence::Unbound;
                    runtime.session = None;
                }
                self.trash = self.sessions.list_trash();
                self.events.push(AppEvent::SessionClosed);
                true
            },
            Ok(false) => {
                tracing::warn!(session = %closing.as_uuid(), "close: nothing to trash");
                false
            },
            Err(err) => {
                tracing::warn!(%err, "failed to trash the closed session");
                false
            },
        }
    }
}

pub(super) fn share_from_now(data_root: &std::path::Path, id: crate::panes::SessionId) {
    if let Err(error) = crate::shared_sessions::SharedCopies::under(data_root).start(id) {
        tracing::warn!(%error, "a new session will stay on this device");
    }
}
