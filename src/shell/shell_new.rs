use super::*;

impl Shell {
    pub fn new(proxy: EventLoopProxy, address: Option<String>) -> Self {
        let stock = crate::application::Application::stock().expect("invalid Turnstone application");
        let run = apparatus_core::RunId(uuid::Uuid::new_v4().to_string());
        Self::new_with_diagnostic_run(proxy, stock, address, run, None)
    }

    pub(crate) fn new_with_diagnostic_run(
        proxy: EventLoopProxy,
        project: crate::application::Application,
        address: Option<String>,
        run: apparatus_core::RunId,
        visit: Option<crate::graph_coop::guest::Visit>,
    ) -> Self {
        let (proxy, events) = ShellEventProxy::channel(proxy);
        let client_limits = crate::client_limits::BrowserClientLimits::from_environment()
            .expect("Turnstone client limit configuration is invalid");
        let root = crate::session::default_turnstone_root();
        let fresh = std::fs::read_dir(&root).map_or_else(
            |error| error.kind() == std::io::ErrorKind::NotFound, |mut entries| entries.next().is_none());
        let (mut app, boot_effects) = App::boot_selected(project.clone(), address.as_deref(), fresh);
        match crate::chrome_layout::ChromeLayout::load_interactive(
            &app.data_root, fresh && !app.session_load_refused(), project.activity_rail,
        ) {
            Ok(layout) => {
                let mut chrome = app.shell_chrome_config().clone();
                chrome.layout = layout;
                app.set_shell_chrome_config(chrome);
            },
            Err(error) => tracing::warn!(%error, "chrome placement could not be loaded"),
        }
        let initial_provider = ApplicationSettingsProvider::load(&app.data_root).unwrap_or_else(|error| {
            tracing::warn!(%error, "application settings could not be loaded at shell startup");
            ApplicationSettingsProvider::from_failed_load(&app.data_root, error.to_string())
        });
        let device_label = initial_provider.settings().device_label.clone();
        if let Some(history) = initial_provider.settings().document_history.get("turnstone.personal") {
            app.document_versions.configure(history.triggers.clone());
        }
        let live_settings = LiveSettingsHandle::from_provider(initial_provider);
        app.apply_chrome_settings_snapshot(&live_settings.snapshot());
        live_settings.attach_controls(&app);
        let policy_path = crate::web_policy::default_policy_path(&app.data_root);
        let policy_registry = crate::web_policy::PermissionRegistry::load(
            "default",
            crate::web_policy::ProfileStorage::Persistent(policy_path),
        )
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "persistent web policy is unavailable; using an isolated in-memory profile");
            crate::web_policy::PermissionRegistry::private("default-fallback")
        });
        let request_timeout = std::env::var("TURNSTONE_WEB_REQUEST_TIMEOUT_MS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .map(std::time::Duration::from_millis)
            .unwrap_or_else(|| std::time::Duration::from_secs(30));
        let web_policy = crate::web_policy::WebPolicyService::new(policy_registry, request_timeout);

        let gemini_trust = Arc::new(
            crate::gemini_trust::GeminiTrustStore::load(&app.data_root)
                .expect("Turnstone could not open its durable Gemini trust store"),
        );
        fetch::install_smolweb_tofu(gemini_trust.clone());

        let actor_proxy = proxy.clone();
        let actor_wake: armillary::Wake = Arc::new(move || {
            let _ = actor_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let cookie_custody = crate::cookie_custody::CookieCustody::open(&app.data_root)
            .expect("Turnstone could not open its cookie store");
        let site_data = site_data::open(&mut app, &live_settings, &actor_wake);
        let (nomadnet_handle, nomadnet_rx) =
            nomadnet_fetch::spawn(actor_wake.clone(), site_data.network());
        let (micron_submission_handle, micron_submission_rx) =
            nomadnet_fetch::spawn_submissions(actor_wake.clone(), site_data.network());
        let stores = site_data.stores();
        let smolweb_pack = crate::engine_pack::SmolwebPack::new(&app.data_root);
        smolweb_pack.bind_session(
            (!app.session_load_refused())
                .then(|| app.session_dir())
                .as_deref(),
        );
        live_settings.publish_pack_settings(smolweb_pack.settings());
        let network_offline = crate::offline::enabled();
        let offline_attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (fetch_handle, fetch_rx) = if network_offline {
            fetch_port::FetchPort::offline(actor_wake.clone(), offline_attempts.clone())
        } else {
            fetch_port::FetchPort::network(actor_wake.clone(), stores, client_limits, &smolweb_pack)
                .expect("Turnstone could not start its fetch actor")
        };
        let blocking_fetch: Arc<dyn fetch::Fetch> = if network_offline {
            Arc::new(crate::offline::NoNetwork(offline_attempts.clone()))
        } else {
            Arc::new(
                fetch::NetFetch::new(stores).expect("Turnstone could not build its fetch handle"),
            )
        };

        let download_proxy = proxy.clone();
        let download_wake: armillary::Wake = Arc::new(move || {
            let _ = download_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let (download_handle, download_rx) = crate::download::spawn_downloads(download_wake);

        let bin_proxy = proxy.clone();
        let bin_wake: armillary::Wake = Arc::new(move || {
            let _ = bin_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let (bin_handle, bin_rx) = crate::recycle::spawn_bin_for_session(
            bin_wake,
            (!app.session_load_refused()).then(|| crate::recycle::bin_dir(&app.session_dir())),
        );
        let (history_handle, history_rx) =
            crate::history_page::worker::spawn_history_worker(actor_wake.clone());

        let trail_proxy = proxy.clone();
        let trail_wake: armillary::Wake = Arc::new(move || {
            let _ = trail_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let capture_library = crate::place::captured_collection::LocalCaptureLibrary::default();
        let storage_limits = app.research_storage_limits();
        app.research.set_storage_limits(storage_limits.clone());
        let (trail_handle, trail_rx) = crate::trail_memory::spawn_trail_for_session_with_limits(
            trail_wake,
            (!app.session_load_refused())
                .then(|| crate::trail_memory::memory_dir(&app.session_dir())),
            capture_library.clone(),
            app.source_capture_generation,
            storage_limits,
        );
        let trail_handle = Arc::new(trail_handle);
        let (identity_tx, identity_rx) = std::sync::mpsc::channel();
        let identity_transport = crate::identity_worker::transport_from_environment();
        let (mod_turn_tx, mod_turn_rx) = std::sync::mpsc::channel();
        if let Some(mods) = &app.mods {
            mods.set_network(if network_offline {
                crate::mod_projects::ModNetwork::offline(offline_attempts.clone())
            } else {
                crate::mod_projects::ModNetwork::new(
                    netfetcher::FetchContext::permissive().transport,
                    client_limits.resources,
                )
            });
            let turn_proxy = proxy.clone();
            mods.on_turn(Box::new(move |end| {
                let _ = mod_turn_tx.send(end);
                let _ = turn_proxy.send_event(crate::shell::ShellEvent::ActorWake);
            }));
        }
        let research_proxy = proxy.clone();
        let research_wake: armillary::Wake = Arc::new(move || {
            let _ = research_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let clip_proxy = proxy.clone();
        let clip_wake: armillary::Wake = Arc::new(move || {
            let _ = clip_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let clip_owner = crate::retained_clip::owner_worker::Worker::spawn(clip_wake);
        app.research.set_clip_owner(clip_owner.clone());
        let research_worker = crate::research_search::Worker::spawn(
            app.research.clone(),
            trail_handle.clone(),
            research_wake,
        );

        let place_proxy = proxy.clone();
        let place_wake: armillary::Wake = Arc::new(move || {
            let _ = place_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let place_settings = crate::place::worker::PlaceWorkerSettings {
            capture_library: capture_library.clone(),
            ..crate::place::worker::PlaceWorkerSettings::default()
        };
        let (place_handle, place_rx) =
            crate::place_service::configure(place_wake.clone(), place_settings.clone());
        if let Some(root) = &app.identity {
            place_handle.command(crate::place::worker::PlaceWorkerCommand::AdoptIdentity(
                root.clone(),
            ));
        }
        let custody_generation = Arc::new(std::sync::atomic::AtomicU64::new(1));
        let custody_proxy = proxy.clone();
        let custody_wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = custody_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let custody_setup = match crate::custody_binding::Setup::connect(
            custody_generation.clone(),
            custody_wake.clone(),
            device_label.clone(),
        ) {
            Ok((setup, events)) => Some((setup, events)),
            Err(error) => {
                tracing::warn!(%error, "profile custody connection remains pending");
                None
            },
        };
        let mut pending_publish_source = None;

        #[cfg(feature = "scripted-webgl")]
        let scripted_webgl = Some(scripted_webgl::ScriptedWebGl::default());
        let mut content_engines = content_engines_with_client_limits(
            client_limits,
            stores,
            #[cfg(feature = "scripted-webgl")]
            scripted_webgl.as_ref(),
            #[cfg(feature = "scripted-webgl")]
            site_data.page_store().clone(),
            #[cfg(feature = "scripted-webgl")]
            proxy.clone(),
        );
        smolweb_pack.register(&mut content_engines);
        content_engines.register(Box::new(crate::mod_parser::ModParserEngine::new(
            app.mods.clone(),
        )));
        content_engines.register(Box::new(crate::page_source::SourceSessionEngine(
            app.project.source_view(),
        )));
        let route_policy = standard_route_policy();
        #[cfg(feature = "scripted-webgl")]
        let route_policy = {
            let mut policy = route_policy;
            if let Some(engine_id) = scripted_webgl::default_engine_from_environment() {
                for rule in &mut policy.rules {
                    if rule.engine_id == inker::routing::ENGINE_GENET_LIVERY {
                        rule.engine_id = engine_id.into();
                    }
                }
            }
            policy
        };
        #[cfg(feature = "scripted-webgl")]
        let cue_frames = cue_content::CueFrames::with_scripted_webgl(scripted_webgl.clone());
        let knot_proxy = proxy.clone();
        let knot_wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = knot_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let mut knot_clip = None;
        let mut knot_notes_root = None;
        let mut knot_evidence_root = None;
        let device_receipts_service =
            match crate::device_receipts_service::DeviceReceiptsService::start() {
                Ok(service) => Some(Arc::new(service)),
                Err(error) => {
                    tracing::warn!(%error, "device receipts reader is unavailable");
                    None
                },
            };
        let knot_visits = crate::knot_authoring::KnotVisits::default();
        #[cfg(feature = "authoring")]
        match crate::knot_authoring::KnotAuthoringEngine::for_profile(
            knot_wake,
            knot_visits.clone(),
            &app.data_root,
        ) {
            Ok(Some(mut engine)) => {
                engine.set_checkpoint_hooks(Arc::new(app.document_versions.clone()));
                knot_clip = engine.clip_handle();
                knot_notes_root = engine.notes_root();
                knot_evidence_root = engine.evidence_root();
                app.document_versions.set_evidence_root(knot_evidence_root.clone());
                pending_publish_source = engine.take_publish_source();
                content_engines.register(Box::new(engine));
            },
            Ok(None) => {},
            Err(error) => tracing::warn!(%error, "Knot authoring is unavailable"),
        }

        let clipboard = super::clipboard::open_clipboard();

        let mut surface_providers = crate::contributed_surface::SurfaceProviderRegistry::new();
        let open_guest = visit.is_some();
        let guest_proxy = proxy.clone();
        surface_providers
            .register_provider(
                crate::graph_coop::guest::Provider::new(
                    Arc::new(move || {
                        let _ = guest_proxy.send_event(crate::shell::ShellEvent::ActorWake);
                    }),
                    app.data_root.clone(),
                )
                .with_visit(visit),
            )
            .expect("the invited graph provider is unique");
        let personae_proxy = proxy.clone();
        surface_providers
            .register_provider(crate::personae_surface::PersonaeProvider::new(Arc::new(
                move || {
                    let _ = personae_proxy.send_event(crate::shell::ShellEvent::ActorWake);
                },
            )))
            .expect("the Personae provider is unique");
        surface_providers
            .register_provider(
                proxy.resident_graph_provider(actor_wake.clone(), app.research.1.clone()),
            )
            .expect("the resident graph provider is unique");
        let structured_source = structured_source::Reader::default();
        let zoom_dial =
            builtin_surfaces::register(&mut surface_providers, &structured_source, &app, &proxy, &actor_wake);
        let mod_viewer = crate::mod_viewer::Handles::default();
        app.sync_research_context();
        let answers_proxy = proxy.clone();
        let answers_wake: armillary::Wake = Arc::new(move || {
            let _ = answers_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        #[cfg(feature = "inference")]
        surface_providers
            .register_provider(crate::inference_surface::AnswerProvider::new(
                Arc::new(crate::trail_memory::CaptureInferenceOwner {
                    trail: trail_handle.clone(),
                    bridge: app.research.clone(),
                }),
                answers_wake,
                app.research.clone(),
            ))
            .expect("the answer provider is unique");
        let redshank_docks = crate::redshank_episode_surface::RedshankDocks::new();
        surface_providers
            .register_provider(
                crate::redshank_episode_surface::RedshankEpisodeProvider::new(
                    redshank_docks.clone(),
                ),
            )
            .expect("the Redshank episode provider is unique");
        if app.session_load_refused() {
            app.redshank = crate::redshank_host::RedshankHost::detached(
                crate::redshank_host::Output::Device,
                blocking_fetch,
            );
        } else {
            app.redshank = crate::redshank_host::RedshankHost::open(
                &app.session_dir(),
                crate::redshank_host::Output::Device,
                blocking_fetch,
            );
        }
        #[cfg(feature = "audio")]
        let audio =
            crate::audio::Audio::install(&app.redshank, &mut surface_providers, actor_wake.clone());
        let redshank_proxy = proxy.clone();
        app.redshank.set_wake(Arc::new(move || {
            let _ = redshank_proxy.send_event(crate::shell::ShellEvent::ActorWake);
        }));
        let native_proxy = proxy.clone();
        let native_frame_wake: armillary::Wake = Arc::new(move || {
            let _ = native_proxy.send_event(crate::shell::ShellEvent::NativeFrameReady);
        });
        let seen_clips = app.data_root.join("seen-clips");
        let shared_sessions =
            super::shared_sessions::start(&app.data_root, app.session_id, Arc::clone(&actor_wake));
        let communities = super::communities::start(&app.data_root, Arc::clone(&actor_wake));
        let mut shell = Self {
            app,
            live_settings,
            proxy,
            actor_wake_pending: false,
            session_saves: Default::default(),
            shared_sessions,
            communities,
            last_note: None,
            native_frames: Default::default(),
            native_frame_wake,
            fetch_handle,
            fetch_wake: actor_wake,
            client_limits,
            network_offline,
            offline_attempts,
            gemini_trust,
            fetch_rx,
            cookie_custody,
            site_data,
            sites: None,
            hosted_cookies: Default::default(),
            nomadnet_handle,
            nomadnet_rx,
            micron_submission_handle,
            micron_submission_rx,
            download_handle,
            download_rx,
            bin_handle,
            bin_rx,
            history_handle,
            history_rx,
            trail_handle,
            trail_rx,
            identity_tx,
            identity_rx,
            mod_turn_rx,
            identity_transport,
            research_worker,
            clip_owner,
            pending_clip_actions: HashMap::new(),
            pending_clip_export_prepares: HashMap::new(),
            pending_clip_export_commits: HashMap::new(),
            pending_clip_imports: HashMap::new(),
            latest_clip_retention: None,
            pending_clip_retains: HashMap::new(),
            part_work: Default::default(),
            reader_recovery: Default::default(),
            pending_clip_reads: HashMap::new(),
            shared_clips: Default::default(),
            shared_sources: Default::default(),
            ready_clip_reads: HashMap::new(),
            neighborhood_passages: HashMap::new(),
            structured_source,
            zoom_dial,
            mod_viewer,
            place_handle,
            place_settings,
            place_wake,
            capture_library,
            custody_trail_ready: None,
            pending_place_reopen: None,
            place_rx,
            custody_generation,
            custody_setup,
            custody_expected_principal: None,
            custody_binding: None,
            retired_setups: Vec::new(),
            retired_watchers: Vec::new(),
            custody_wake,
            custody_device_label: device_label,
            pending_publish_source,
            pending_trail: Vec::new(),
            clipboard,
            cursor: (0.0, 0.0),
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
            shared_scenario: shared_scenario_from_env(),
            scenario_queued_action: None,
            pending_scenario_wait: None,
            pending_coop_wait: None,
            held_contributed_click: None,
            contributed_click_request: 0,
            observed_events: VecDeque::with_capacity(128),
            address_event_history: Default::default(),
            reader_event_history: Default::default(),
            diagnostic_observations:
                crate::diagnostic_observations::DiagnosticObservations::from_env_for_run(run),
            shared_out_dir: shared_out_dir_from_env(),
            pending_capture: None,
            pending_capture_readback: None,
            pending_native_diagnostics: Vec::new(),
            main_receipt: Default::default(),
            #[cfg(feature = "canvas-gpu-nodes")]
            staged_node_textures: Default::default(),
            pending_lens_capture: None,
            pending_lens_capture_window: None,
            window: None,
            native_title: String::new(),
            a11y_adapter: None,
            a11y_actions: Default::default(),
            a11y_epoch: None,
            a11y_native_frame: None,
            a11y_surface_layout: Vec::new(),
            surface_a11y: Default::default(),
            host: None,
            render_recovery: None,
            primary_recovery: None,
            render_recovery_blocked: None,
            width: 1024,
            height: 600,
            content_engines: Arc::new(content_engines),
            smolweb_pack,
            engine_pack_poll: std::time::Instant::now(),
            #[cfg(feature = "scripted-webgl")]
            scripted_webgl,
            pelt_surface_engines: Arc::new(inker::SurfaceEngineRegistry::new()),
            content_sessions: NodeDocuments::default(),
            #[cfg(feature = "scripted-webgl")]
            cue_frames,
            #[cfg(not(feature = "scripted-webgl"))]
            cue_frames: Default::default(),
            surface_engines: inker::SurfaceEngineRegistry::new(),
            #[cfg(all(feature = "weld", windows))]
            weld_runtime: None,
            #[cfg(all(
                feature = "servo",
                any(windows, target_os = "macos", target_os = "linux")
            ))]
            servo_recovery: None,
            surface_poll_clock: surface_poll::SurfacePollClock::new(
                surface_poll_interval_from_env(),
            ),
            document_clock: content_pool::DocumentClock::new(surface_poll_interval_from_env()),
            primary_focused: true,
            focus_from_keys: false,
            pointer_over: None,
            pointer_moved: false,
            physics_display_rate_last_observed: None,
            surface_find_requests: std::collections::HashMap::new(),
            page_captures: page_capture::CaptureCorrelation::default(),
            #[cfg(any(
                all(feature = "weld", target_os = "macos"),
                all(any(feature = "weld", feature = "scry", feature = "servo"), windows)
            ))]
            surface_frames: std::collections::HashMap::new(),
            #[cfg(all(feature = "scry", windows))]
            page_media: Default::default(),
            #[cfg(all(feature = "scry", windows))]
            scry_factory: None,
            #[cfg(all(
                feature = "servo",
                any(windows, target_os = "macos", target_os = "linux")
            ))]
            servo_factory: None,
            #[cfg(all(feature = "scry", windows))]
            scry_frame_importers: std::collections::HashMap::new(),
            pending_surface_spawns: Vec::new(),
            knot_visits,
            pending_visit_spawns: Vec::new(),
            next_visit_request: 1,
            knot_visit_refusals: Vec::new(),
            knot_clip,
            #[cfg(feature = "authoring")]
            clip_signing: None,
            #[cfg(feature = "authoring")]
            pending_knot_clips: HashMap::new(),
            knot_notes_root,
            knot_evidence_root,
            clip_offers: HashMap::new(),
            #[cfg(feature = "authoring")]
            notebook: Default::default(),
            reader_quotes: Default::default(),
            #[cfg(feature = "authoring")]
            pending_reader_note_jump: None,
            route_policy,
            web_policy,
            epoch: std::time::Instant::now(),
            pending_fetches: browse::PendingFetches::remembering_clips(
                browse::SeenClips::kept_in(seen_clips),
            ),
            pointer_capture: None,
            contributed_pointer: None,
            surface_pointer_buttons: inker::PointerButtons::NONE,
            touch_input: window_input::TouchInput::default(),
            input_window: 0,
            window_focus: HashMap::new(),
            window_buttons: HashMap::new(),
            events,
            page_drag: Default::default(),
            host_file_drag: HostFileDrag::default(),
            hovered_surface: None,
            content_scroll_moved: None,
            publish_service: None,
            shared_knot_service: None,
            device_receipts_service,
            renderers: Default::default(),
            outer_frames: Default::default(),
            outer_capture: None,
            outer_focus: None,
            #[cfg(windows)]
            caption_bridges: HashMap::new(),
            frame_resize_cursors: Default::default(),
            titlebar_clicks: HashMap::new(),
            system_watch: None,
            surface_providers,
            #[cfg(feature = "audio")]
            audio,
            redshank_docks,
            hovered_pane: None,
            chrome: crate::chrome_view::ChromeSurfaces::for_project(project),
            wb_tab_drag: None,
            wb_divider_drag: None,
            divider_drag: None,
            lens_divider_drag: None,
            lens_windows: std::collections::HashMap::new(),
            pending_windows: Vec::new(),
            theme_editor: None,
            theme_editor_requested: false,
            close_after_theme_editor: false,
            alembic_workshop: None,
            alembic_workshop_requested: false,
            close_after_alembic_workshop: false,
        };
        shell.start_peer_services();
        shell.publish_engine_inventory();
        shell.run_effects(boot_effects);
        shell.look_at_shared_sessions();
        shell.save_shared_session();
        if open_guest {
            use crate::graph_coop::guest;
            shell.act(crate::action::Action::OmnibarClose);
            shell.act(crate::action::Action::SummonContributedPane {
                kind: crate::panes::PaneKindId::new(guest::PANE_KIND),
                source: guest::source(),
            });
        }
        shell
    }
}
