use super::*;

impl Shell {
    pub(super) fn publish_engine_inventory(&mut self) {
        let mut entries = project_engine_inventory(&self.content_engines, &self.surface_engines);
        entries.retain_mut(|engine| {
            if let Some(availability) = self.smolweb_pack.parser_availability(&engine.id) {
                if matches!(
                    availability,
                    crate::content::EngineAvailability::Unavailable { .. }
                ) {
                    return false;
                }
                engine.availability = availability;
            }
            true
        });
        self.app.engine_inventory = entries;
    }

    pub(super) fn rebind_smolweb_session(&mut self) {
        let directory = (!self.app.session_load_refused()).then(|| self.app.session_dir());
        self.smolweb_pack.bind_session(directory.as_deref());
        self.pending_fetches.forget_requests();
        self.fetch_handle = fetch_port::FetchPort::Closed;
        let offline = || {
            fetch_port::FetchPort::offline(self.fetch_wake.clone(), self.offline_attempts.clone())
        };
        (self.fetch_handle, self.fetch_rx) = if self.network_offline {
            offline()
        } else {
            fetch_port::FetchPort::network(
                self.fetch_wake.clone(),
                self.site_data.stores(),
                self.client_limits,
                &self.smolweb_pack,
            )
            .unwrap_or_else(|error| {
                tracing::error!(%error, "could not open the session fetch actor");
                offline()
            })
        };
        self.publish_engine_inventory();
        self.live_settings
            .publish_pack_settings(self.smolweb_pack.settings());
    }

    pub(super) fn apply_pack_settings(&mut self) {
        self.publish_pack_listings();
        let edits = self.live_settings.take_pack_edits();
        if edits.is_empty() {
            return;
        }
        let mut error = None;
        for edit in edits {
            if let Err(failure) = self.smolweb_pack.edit(edit) {
                error = Some(format!(
                    "Could not save {} settings: {failure}",
                    edit.capability.label()
                ));
            }
        }
        self.live_settings.report_status(None);
        self.refresh_engine_pack();
        if error.is_some() {
            self.live_settings.report_status(error);
        }
        self.request_redraw();
    }

    pub(super) fn poll_engine_pack(&mut self, now: std::time::Instant) {
        if now < self.engine_pack_poll {
            return;
        }
        self.engine_pack_poll = now + std::time::Duration::from_secs(1);
        let contributed_changed = self.renderers.contributed.poll();
        #[cfg(feature = "authoring")]
        self.poll_local_document_versions();
        if self.refresh_engine_pack() || contributed_changed {
            self.request_redraw();
        }
    }

    #[cfg(feature = "authoring")]
    pub(super) fn bind_document_showing(&mut self, node: uuid::Uuid) {
        if let Some(session) = self.document_session(node) {
            session.show_as(node);
        }
    }

    #[cfg(feature = "authoring")]
    fn document_session(
        &mut self,
        node: uuid::Uuid,
    ) -> Option<&mut crate::knot_authoring::KnotDocumentSession> {
        self.content_sessions
            .session_mut(&node)?
            .as_any()
            .downcast_mut()
    }

    /// Carries out one relationship choice confirmed in a document's version history.
    #[cfg(feature = "authoring")]
    fn apply_document_relation(&mut self, node: uuid::Uuid) {
        let Some(choice) = self
            .document_session(node)
            .and_then(|session| session.take_relation())
        else {
            return;
        };
        let source = self
            .app
            .pane_or_unique_member_graph(node)
            .and_then(|graph| self.app.focused_relationship_source(graph, node));
        let changed = source.is_some_and(|source| {
            let before = self.app.editable_relationship_assertions(source);
            self.act(crate::action::Action::EditRelationship(crate::document_versions::relationship_edit(choice, source)));
            self.app
                .document_versions
                .project(*self.app.session_id.as_uuid(), self.app.graph_runtimes.graph());
            before != self.app.editable_relationship_assertions(source)
        });
        if let Some(session) = self.document_session(node) {
            session.relation_changed(changed);
        }
    }

    #[cfg(feature = "authoring")]
    fn poll_local_document_versions(&mut self) {
        use crate::knot_authoring::KnotDocumentSession;

        let nodes: Vec<_> = self.content_sessions.iter().map(|(node, _)| *node).collect();
        let mut changed = false;
        for node in nodes {
            self.bind_document_showing(node);
            self.apply_document_relation(node);
            let redraw = self
                .content_sessions
                .session_mut(&node)
                .and_then(|session| session.as_any().downcast_mut::<KnotDocumentSession>())
                .is_some_and(KnotDocumentSession::poll_checkpoint_clock);
            if redraw {
                self.content_sessions
                    .pool
                    .invalidate_paint(&content_pool::ContentKey::Node(node));
                changed = true;
            }
        }
        if changed {
            self.request_pending_document_redraws();
        }
    }

    fn refresh_engine_pack(&mut self) -> bool {
        let previous = std::mem::take(&mut self.app.engine_inventory);
        self.publish_engine_inventory();
        let inventory_changed = self.app.engine_inventory != previous;
        let previous = self.live_settings.pack_settings();
        let next = self.smolweb_pack.settings();
        let disabled: Vec<_> = next.newly_disabled_parsers(&previous).collect();
        let settings_changed = self.live_settings.publish_pack_settings(next);
        if !disabled.is_empty() {
            self.reroute_disabled_pack_parsers(&disabled);
        }
        settings_changed || inventory_changed
    }

    #[cfg(all(feature = "weld", any(windows, target_os = "macos")))]
    pub(super) fn ensure_weld_engine(&mut self) -> Result<(), String> {
        if self
            .surface_engines
            .contains(inker::routing::ENGINE_WELD_CHROMIUM)
        {
            return Ok(());
        }
        let host = self
            .host
            .as_ref()
            .ok_or_else(|| "the Turnstone wgpu host is not ready".to_string())?;
        #[cfg(windows)]
        let cef_path = weld::runtime_path().ok_or_else(|| {
            "set TURNSTONE_CEF_PATH (or CEF_PATH) before selecting weld.chromium".to_string()
        })?;
        #[cfg(windows)]
        let cache_root = self.app.data_root.join("weld").join("cef-cache");
        #[cfg(windows)]
        let runtime = match &self.weld_runtime {
            Some(runtime) => runtime.clone(),
            None => {
                let runtime = weld::initialize_runtime(cef_path, &cache_root)?;
                self.weld_runtime = Some(runtime.clone());
                runtime
            },
        };
        #[cfg(target_os = "macos")]
        let runtime = weld::runtime()?;
        let factory = weld::TurnstoneWeldFactory::new(
            runtime,
            host.device().clone(),
            host.queue().clone(),
            crate::download::configured_download_dir(&self.app.data_root),
        );
        self.surface_engines
            .register(Box::new(weld_engine::WeldEngine::new(Arc::new(factory))));
        self.publish_engine_inventory();
        Ok(())
    }

    #[cfg(not(all(feature = "weld", any(windows, target_os = "macos"))))]
    pub(super) fn ensure_weld_engine(&mut self) -> Result<(), String> {
        Err("weld.chromium is available in a Windows or macOS build with `--features weld`".into())
    }

    #[cfg(all(feature = "scry", windows))]
    pub(super) fn ensure_scry_engine(&mut self) -> Result<(), String> {
        if self
            .surface_engines
            .contains(inker::routing::ENGINE_SCRYING_WEB)
        {
            return Ok(());
        }
        let host = self
            .host
            .as_ref()
            .ok_or_else(|| "the Turnstone wgpu host is not ready".to_owned())?;
        let factory = Arc::new(scry::TurnstoneScryFactory::new(
            host.device().clone(),
            host.queue().clone(),
            crate::download::configured_download_dir(&self.app.data_root),
        ));
        self.surface_engines
            .register(Box::new(scry::TurnstoneScryEngine::new(factory.clone())));
        self.scry_factory = Some(factory);
        self.publish_engine_inventory();
        Ok(())
    }

    #[cfg(not(all(feature = "scry", windows)))]
    pub(super) fn ensure_scry_engine(&mut self) -> Result<(), String> {
        Err("scrying.web is available only in a Windows build with `--features scry`".into())
    }

    #[cfg(all(
        feature = "servo",
        any(windows, target_os = "macos", target_os = "linux")
    ))]
    pub(super) fn ensure_servo_engine(&mut self) -> Result<std::path::PathBuf, String> {
        if let Some(factory) = &self.servo_factory {
            return Ok(factory.profile_dir().to_owned());
        }
        let host = self
            .host
            .as_ref()
            .ok_or_else(|| "the Turnstone wgpu host is not ready".to_owned())?;
        if let Some(recovery) = &self.servo_recovery {
            let factory = Arc::new(
                recovery
                    .rebind(host.device().clone(), host.queue().clone())
                    .map_err(|error| error.to_string())?,
            );
            let profile = factory.profile_dir().to_owned();
            self.surface_engines
                .register(Box::new(graft_engine::GraftEngine::new(factory.clone())));
            self.servo_factory = Some(factory);
            self.servo_recovery = None;
            self.publish_engine_inventory();
            return Ok(profile);
        }
        let profile_name = match std::env::var("TURNSTONE_SERVO_PROFILE") {
            Ok(name) => name,
            Err(std::env::VarError::NotPresent) => "Default".into(),
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err("TURNSTONE_SERVO_PROFILE must be valid UTF-8".into());
            },
        };
        let profile = servo_profile_directory(
            &self.app.data_root,
            &profile_name,
            std::env::var_os("TURNSTONE_SERVO_PROFILE_DIR").map(std::path::PathBuf::from),
        )?;
        std::fs::create_dir_all(&profile).map_err(|error| {
            format!(
                "could not create Servo profile {}: {error}",
                profile.display()
            )
        })?;
        let profile = effects::browser_profile_path(profile.canonicalize().map_err(|error| {
            format!(
                "could not resolve Servo profile {}: {error}",
                profile.display()
            )
        })?)?;
        let proxy = self.proxy.clone();
        let factory = Arc::new(
            servo::ServoHostOptions {
                profile_name,
                profile_dir: profile.clone(),
            }
            .into_factory(
                host.device().clone(),
                host.queue().clone(),
                Arc::new(move || {
                    let _ = proxy.send_event(crate::shell::ShellEvent::ActorWake);
                }),
            )
            .map_err(|error| error.to_string())?,
        );
        self.surface_engines
            .register(Box::new(graft_engine::GraftEngine::new(factory.clone())));
        self.servo_factory = Some(factory);
        self.publish_engine_inventory();
        Ok(profile)
    }

    #[cfg(not(all(
        feature = "servo",
        any(windows, target_os = "macos", target_os = "linux")
    )))]
    pub(super) fn ensure_servo_engine(&mut self) -> Result<std::path::PathBuf, String> {
        Err("graft.servo is available only in a Windows, macOS or Linux build with `--features servo`".into())
    }

    pub(super) fn poll_live_settings(&mut self) -> bool {
        let settings = self.live_settings.snapshot();
        self.follow_settings(&settings);
        let changed = self.app.apply_chrome_settings_snapshot(&settings);
        let effects = self.app.follow_history_settings();
        self.run_effects(effects);
        changed
    }

    pub(super) fn act(&mut self, action: Action) {
        let _ = self.act_with_command(action, None);
    }

    pub(super) fn invoke_named(&mut self,id:String) {
        if let Some(action)=self.app.surface_action(&id) {
            let _=self.act_command(action);
        } else {
            self.live_settings.report_status(Some(format!("Missing command provider: {id}")));
            self.act(Action::InvokeNamed(id));
        }
    }

    pub(super) fn act_command(&mut self, action: Action) -> Option<cambium::Outcome> {
        let invocation = self.app.command_invocation(&action);
        self.act_with_command(action, invocation)
    }

    pub(super) fn act_with_command(
        &mut self,
        action: Action,
        invocation: Option<cambium::Invocation>,
    ) -> Option<cambium::Outcome> {
        if matches!(&action, Action::DuplicateView | Action::TearOutTile { .. }) {
            self.retain_reading_positions();
        }
        let opens_neighborhood = matches!(&action, Action::SummonPane(kind) | Action::ToggleToolPane(kind)
            if kind.as_str() == crate::panes::kind::RESOURCE_NEIGHBORHOOD);
        let passage = if opens_neighborhood {
            self.neighborhood_selection()
        } else {
            None
        };
        let retention_request =
            if let Action::RetainProducerSelection { choice, selection } = &action {
                let request = uuid::Uuid::new_v4();
                self.latest_clip_retention = Some(super::clip_retaining::RetainStatus {
                    request,
                    choice: choice.clone(),
                    result: None,
                });
                Some((request, choice.clone(), selection.clone()))
            } else {
                None
            };
        let accepted_text = self.accepts_controlled_text();
        let closing = match &action {
            Action::CloseActivePane => self.app.active_pane,
            Action::OuterWorkspace {
                event: workbench::WorkspaceEvent::Tile(workbench::TileEvent::Closed(id)),
                ..
            } => Some(crate::panes::PaneId(id.0)),
            _ => None,
        };
        #[cfg(feature = "audio")]
        if let Some(target) = closing
            && !self.can_close_recorders(|id, _| id == target)
        {
            return None;
        }
        let (effects, outcome) = match invocation {
            Some(invocation) => self.app.invoke_command(&invocation),
            None => (self.app.update(action), None),
        };
        if opens_neighborhood
            && let Some(pane) = self.app.active_pane
            && self.pane_content(pane).is_some_and(|content| {
                content.kind_id().as_str() == crate::panes::kind::RESOURCE_NEIGHBORHOOD
            })
        {
            self.neighborhood_passages.remove(&pane);
            if let Some(passage) = passage {
                self.neighborhood_passages.insert(pane, passage);
            }
        }
        if let Some((request, choice, selection)) = retention_request {
            let dispatched = effects.iter().any(|effect| matches!(effect,
                Effect::RetainProducerSelection { choice: c, selection: s } if c == &choice && s == &selection));
            if !dispatched {
                if let Some(status) = self
                    .latest_clip_retention
                    .as_mut()
                    .filter(|status| status.request == request)
                {
                    status.record(request, Err("The retained selection was refused".into()));
                }
            }
        }
        if let Some(pane) = closing
            && self.app.space_of(pane).is_none()
        {
            self.evict_pane_renderer(pane);
        }
        let accepts_text = self.accepts_controlled_text();
        if accepts_text != accepted_text
            && let Some(window) = self.window.as_ref()
        {
            window.set_ime_allowed(accepts_text);
        }
        self.run_effects(effects);
        outcome
    }

    pub(super) fn evict_pane_renderer(&mut self, pane: crate::panes::PaneId) {
        if self.pointer_capture == Some(crate::surface::SurfaceKind::Pane(pane))
            || self.contributed_pointer.is_some_and(|admitted| {
                admitted.surface.kind == crate::surface::SurfaceKind::Pane(pane)
            })
        {
            self.cancel_content_pointer();
        }
        self.renderers.evict(pane);
        self.neighborhood_passages.remove(&pane);
        let lens_slots = self.app.lenses.len();
        let targets: Vec<_> = self.app.reading.trails.keys()
            .filter(|target| target.pane == pane && target.view.is_some())
            .copied()
            .collect();
        self.content_sessions.retain_appearances(|node, id| {
            !targets.iter().any(|target| {
                target.member == node && (0..=lens_slots).any(|window| target.appearance(window as u64) == id)
            }) && !crate::surface::appearance::reader_appearance_belongs_to_pane(
                id, node, pane, lens_slots,
            )
        });
        if self.hovered_pane == Some(pane) {
            self.hovered_pane = None;
        }
    }

    pub(super) fn sync_content_placements(&mut self) {
        use content_pool::HostPlacement;
        self.retain_reading_positions();
        let focus = if self.app.omnibar.open
            || self.app.document_find.open
            || self.app.user_agent_decision.is_open()
            || self.outer_focus.is_some()
        {
            crate::surface::FocusTarget::Chrome
        } else {
            self.app.focus
        };
        let appearance = &self.app.shell_chrome_config().appearance;
        let color_mode = appearance.tabard_mode().profile();
        let colors = content_pool::PlacementColors::for_appearance(appearance);
        let placement = |surface: crate::surface::Surface, window, active, scale| {
            let mut host = HostPlacement::for_focus(surface, window, active, focus, scale);
            host.color_mode = color_mode;
            host.colors = colors.clone();
            host.reading_preferences = self.app.reading.for_surface(surface, window);
            host.reading_anchor = self
                .app
                .reading
                .anchors
                .iter()
                .find_map(|(target, anchor)| {
                    (target.appearance(window) == surface.id).then(|| anchor.clone())
                });
            host
        };
        let mut placements: Vec<_> = self
            .surface_plan()
            .into_iter()
            .map(|surface| {
                placement(
                    surface,
                    0,
                    self.primary_focused,
                    self.app.shell_chrome_config().layout_scale(0) as f64,
                )
            })
            .collect();
        let mut lenses: Vec<_> = self.lens_windows.values().collect();
        lenses.sort_by_key(|lens| lens.ordinal);
        for lens in lenses {
            placements.extend(
                self.lens_plan(lens.ordinal, lens.width, lens.height)
                    .into_iter()
                    .map(|surface| {
                        placement(
                            surface,
                            lens.ordinal as u64 + 1,
                            lens.focused,
                            self.app
                                .shell_chrome_config()
                                .layout_scale(lens.ordinal + 1) as f64,
                        )
                    }),
            );
        }
        self.sync_live_views(&placements);
        self.content_sessions.sync_placements(
            placements,
            self.content_engines.clone(),
            self.pelt_surface_engines.clone(),
            self.epoch,
        );
        #[cfg(feature = "scripted-webgl")]
        self.sync_window_policies();
        self.cue_frames.retain(&self.content_sessions.pool);
        if self
            .content_sessions
            .hosted
            .values_mut()
            .fold(false, |any, state| {
                std::mem::take(&mut state.ime_changed) || any
            })
        {
            self.sync_ime_allowed();
        }
        if let Some(admitted) = self.contributed_pointer
            && !self.contributed_pointer_is_current(admitted)
        {
            self.cancel_content_pointer();
        }
    }

    pub(super) fn pump_visible_documents(&mut self) -> bool {
        let started = std::time::Instant::now();
        self.sync_content_placements();
        let pump_started = std::time::Instant::now();
        let mut visible_pending = false;
        content_pool::pump_document_turn(self, Self::request_pending_document_redraws, |host| {
            for work in host.document_clock.due_work(pump_started) {
                if host
                    .content_sessions
                    .pool
                    .content(&work.content)
                    .and_then(|content| content.session_identity())
                    == Some(work.identity)
                {
                    host.content_sessions.pool.invalidate_paint(&work.content);
                }
            }
            let pending = host.content_sessions.pool.pump();
            #[cfg(feature = "scripted-webgl")]
            host.receive_windows();
            let due = host.document_clock.due_work(std::time::Instant::now());
            for work in &due {
                if host
                    .content_sessions
                    .pool
                    .content(&work.content)
                    .and_then(|content| content.session_identity())
                    == Some(work.identity)
                {
                    host.content_sessions.pool.invalidate_paint(&work.content);
                }
            }
            host.request_document_work_redraws(&due);
            host.document_clock.observe_work(
                pending,
                host.content_sessions.pool.document_work(),
                pump_started,
            );
            visible_pending = host.content_sessions.pool.visible_needs_frame();
        });
        tracing::debug!(target: "turnstone::shell::render",
            document_placement_ms = (pump_started - started).as_secs_f64() * 1000.0,
            document_pump_ms = pump_started.elapsed().as_secs_f64() * 1000.0,
            "native document pump");
        visible_pending
    }
}
