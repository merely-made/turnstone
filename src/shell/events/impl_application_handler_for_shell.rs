use super::*;

impl ApplicationHandler for Shell {
    fn new_events(&mut self, _event_loop: &dyn ActiveEventLoop, cause: StartCause) {
        let started = std::time::Instant::now();
        self.poll_render_recovery();
        self.prune_native_frames();
        self.observe_physics_display_rate(false);
        #[cfg(all(
            feature = "servo",
            any(windows, target_os = "macos", target_os = "linux")
        ))]
        if let Err(error) = super::super::servo::pump() {
            tracing::warn!(%error, "Servo process event pump failed");
        }
        self.drain_surface_web_events();
        let now = std::time::Instant::now();
        #[cfg(feature = "audio")]
        self.service_audio(now);
        self.poll_engine_pack(now);
        let document_due = self.document_clock.poll_due(now);
        let holding_frame = self.defer_file_wait_frame();
        if document_due {
            self.pump_visible_documents();
            // A document timer can fire at display rate even when nothing
            // changes. While an observer holds the frame, let the next paint
            // publish it. Focus, action and actor wakes still refresh directly.
            if !holding_frame {
                self.refresh_a11y_tree();
            }
        }
        let active = self.content_sessions.surface_count() > 0
            || self.shared_scenario.is_some()
            || self.native_frames.active();
        #[cfg(feature = "audio")]
        let active = active || self.audio.has_recorder();
        let surface_due = self.surface_poll_clock.poll_due(active, now);
        if surface_due {
            #[cfg(feature = "audio")]
            if self.audio.has_recorder() {
                self.poll_recorders();
            }
            let dirty = self.poll_hosted_frames();
            if let Some(window) = &self.window
                && self.native_frames.wants(
                    window.id(),
                    !holding_frame && (self.shared_scenario.is_some() || dirty.contains(&0)),
                )
            {
                window.request_redraw();
            }
            for (id, lens) in &self.lens_windows {
                if self.native_frames.wants(
                    *id,
                    self.pending_lens_capture_window == Some(*id)
                        || dirty.contains(&(lens.ordinal as u64 + 1)),
                ) {
                    lens.window.request_redraw();
                }
            }
        }
        tracing::debug!(target: "turnstone::selfdrive", ?cause, document_due, surface_due,
            micros = started.elapsed().as_micros(), "native wake batch prepared");
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.service_private_custody();
        if std::mem::take(&mut self.actor_wake_pending) {
            self.drain_actor_updates(event_loop);
        }
        if self.shared_scenario.is_some()
            && self
                .main_receipt
                .presentation_stalled(self.theme_editor.is_some())
        {
            let mut outcome = self.shared_scenario.take().unwrap().finish();
            outcome.ok = false;
            outcome
                .log
                .push("FAIL: no successful window presentation for ten seconds".into());
            self.write_shared_done(&outcome);
            event_loop.exit();
            return;
        }
        #[cfg(windows)]
        self.settle_missing_page_drag_completion();
        let effects = self.app.tick(crate::denizen::now_ms());
        self.run_effects(effects);
        self.reconcile_mod_pages();
        self.serve_zoom_dial();
        self.follow_pointer();
        let alembic_idle = self.service_alembic_workshop(event_loop);
        #[cfg(all(feature = "scry", windows))]
        self.poll_page_media();
        self.pump_redshank();
        self.pump_research();
        self.poll_saved_reader_quotes();
        #[cfg(feature = "authoring")]
        self.finish_reader_note_jump();
        #[cfg(all(
            feature = "servo",
            any(windows, target_os = "macos", target_os = "linux")
        ))]
        if let Err(error) = super::super::servo::pump() {
            tracing::warn!(%error, "Servo process event pump failed");
        }
        let active = self.content_sessions.surface_count() > 0
            || self.shared_scenario.is_some()
            || self.native_frames.active();
        #[cfg(feature = "audio")]
        let active = active || self.audio.has_recorder();
        let now = std::time::Instant::now();
        if let Some(cmd) = self
            .renderers
            .settings
            .values_mut()
            .find_map(|p| p.poll_member(now))
        {
            self.invoke_named(cmd);
            self.request_redraw();
        }
        if self.chrome.poll_history(now) {
            if let Some(id)=self.chrome.take_held_command(){self.invoke_named(id);}
            self.request_redraw();
        }
        let reading_save = self.save_settled_reading(now);
        let deadline = self
            .surface_poll_clock
            .deadline(active, now)
            .into_iter()
            .chain(self.chrome.history_deadline())
            .chain(
                self.renderers
                    .settings
                    .values()
                    .filter_map(|p| p.hold_deadline()),
            )
            .chain(self.document_clock.deadline(now))
            .chain(reading_save)
            .chain(std::iter::once(self.engine_pack_poll))
            .min()
            .unwrap_or_else(|| now + std::time::Duration::from_secs(60));
        #[cfg(feature = "audio")]
        let deadline = self
            .audio
            .deadline(now)
            .map_or(deadline, |due| due.min(deadline));
        let editor_idle = self.service_theme_editor(event_loop).sooner(alembic_idle);
        self.pump_shared_sessions();
        self.pump_communities();
        self.pump_session_saves();
        let deadline = self
            .session_saves
            .deadline()
            .map_or(deadline, |due| due.min(deadline));
        event_loop.set_control_flow(super::super::appearance_editor::editor_deadline(
            deadline,
            now,
            editor_idle,
        ));
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        self.native_title = self.app.native_window_title(0);
        let attributes = super::super::titlebar::window_attributes()
            .with_title(&self.native_title)
            .with_surface_size(PhysicalSize::new(self.width, self.height))
            .with_visible(false);
        let window: Arc<dyn Window> = Arc::from(
            event_loop
                .create_window(attributes)
                .expect("failed to create the turnstone window"),
        );
        self.publish_titlebar_insets(0, &window);
        self.watch_system_preferences();
        self.a11y_adapter = Some(crate::shell::a11y_bridge::install(
            window.as_ref(),
            self.a11y_actions.clone(),
            self.proxy.clone(),
            &self.native_title,
        ));
        window.set_visible(true);
        let size = window.surface_size();
        self.width = size.width.max(1);
        self.height = size.height.max(1);
        self.app.graph_runtimes.resize(self.width, self.height);
        self.app
            .graph_runtimes
            .set_physics_display_rate(window.current_monitor().and_then(|monitor| {
                monitor
                    .current_video_mode()?
                    .refresh_rate_millihertz()
                    .map(|rate| rate.get())
            }));
        self.physics_display_rate_last_observed = Some(std::time::Instant::now());
        self.app.viewport = (self.width as f32, self.height as f32);
        self.app.reflow_omnibar();

        let options = NetrenderOptions {
            tile_cache_size: Some(
                std::env::var("TURNSTONE_PROFILE_TILE_SIZE")
                    .ok()
                    .and_then(|size| size.parse().ok())
                    .filter(|size| matches!(size, 64 | 128 | 256))
                    .unwrap_or(128),
            ),
            enable_vello: true,
            optional_features: if std::env::var_os("TURNSTONE_PROFILE_GPU_TIMESTAMPS").is_some() {
                genet_render_host::RenderCore::native_worker_diagnostic_features()
            } else {
                wgpu::Features::empty()
            },
            #[cfg(all(any(feature = "weld", feature = "scry", feature = "servo"), windows))]
            backends: Some(wgpu::Backends::DX12),
            #[cfg(all(feature = "weld", target_os = "macos"))]
            backends: Some(wgpu::Backends::METAL),
            ..Default::default()
        };
        tracing::debug!(target: "turnstone::shell::render",
            tile_size = options.tile_cache_size.unwrap_or_default(), "native renderer configuration");
        #[cfg(all(feature = "servo", target_os = "linux"))]
        let booted = super::super::servo::cue::boot_render_core(options).and_then(|core| {
            SurfaceHost::from_shared_core(window.clone(), self.width, self.height, Arc::new(core))
        });
        #[cfg(not(all(feature = "servo", target_os = "linux")))]
        let booted = SurfaceHost::boot(window.clone(), self.width, self.height, options);
        match booted {
            Ok(host) => {
                if (std::env::var_os("TURNSTONE_PROFILE_NATIVE_WORKER").is_some()
                    || std::env::var_os("TURNSTONE_PROFILE_GPU_TIMESTAMPS").is_some())
                    && let Err(error) = host.core().enable_native_worker_diagnostics()
                {
                    tracing::warn!(?error, "native worker profile unavailable");
                }
                self.host = Some(host);
                #[cfg(feature = "canvas-gpu-nodes")]
                self.bind_map_devices();
                self.ensure_render_recovery();
            },
            Err(err) => {
                eprintln!("[turnstone] {err}");
                event_loop.exit();
                return;
            },
        }

        let pending_surface_spawns = std::mem::take(&mut self.pending_surface_spawns);
        for (node, url) in pending_surface_spawns {
            self.run_effects(vec![crate::action::Effect::SpawnContent { node, url }]);
        }

        let proxy = self.proxy.clone();
        let physics_wake: armillary::Wake = Arc::new(move || {
            let _ = proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        self.app.graph_runtimes.offload_physics(physics_wake);

        window.request_redraw();
        self.window = Some(window);
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                crate::shell::ShellEvent::WindowCaption(id, command) => {
                    self.perform_caption(event_loop, id, command);
                },
                #[cfg(all(windows, feature = "scry"))]
                crate::shell::ShellEvent::PageMediaReady => {},
                crate::shell::ShellEvent::ActorWake => self.actor_wake_pending = true,
                crate::shell::ShellEvent::SystemPreferences => self.follow_system_preferences(),
                crate::shell::ShellEvent::NativeFrameReady => self.request_native_frame_redraws(),
                crate::shell::ShellEvent::ResidentAddressAccepted(address) => {
                    self.act(Action::OpenAddress(address));
                },
                crate::shell::ShellEvent::NewSessionIn(origin, here) => {
                    if origin == self.app.session_id {
                        let effects = self.app.new_browsing_session_in(here);
                        self.run_effects(effects);
                    }
                },
                crate::shell::ShellEvent::ListSessions(origin, request) => {
                    self.list_browsing_sessions(origin, request);
                },
                crate::shell::ShellEvent::OpenBoundSession(origin, here, session) => {
                    if origin == self.app.session_id
                        && crate::shared_sessions::SharedCopies::under(&self.app.data_root)
                            .location(session) == Ok(Some(here))
                    {
                        self.act(Action::SwitchSession(session));
                    }
                },
                #[cfg(feature = "authoring")]
                crate::shell::ShellEvent::OpenNotebookNote(origin, address) => {
                    if origin == self.app.session_id {
                        self.act(Action::OpenAddress(address));
                    }
                },
                crate::shell::ShellEvent::SaveResidentRevision(source) => {
                    self.act(Action::SummonContributedPane {
                        kind: crate::panes::PaneKindId::new(crate::resident_graph::PANE_KIND),
                        source,
                    });
                },
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(
            event,
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                ..
            }
        ) {
            self.focus_from_keys = false;
        }
        if let Some(slot) = self
            .window
            .as_ref()
            .filter(|w| w.id() == window_id)
            .map(|_| 0)
            .or_else(|| {
                self.lens_windows
                    .get(&window_id)
                    .map(|lens| lens.ordinal as u64 + 1)
            })
        {
            self.note_pointer(slot, &event);
            if self.deliver_native_touch(slot, &event) {
                return;
            }
        }
        #[cfg(all(feature = "weld", target_os = "macos"))]
        if matches!(
            event,
            WindowEvent::PointerButton {
                button: winit::event::ButtonSource::Mouse(winit::event::MouseButton::Left),
                state: winit::event::ElementState::Released,
                ..
            }
        ) {
            self.release_queued_page_drag(window_id);
        }
        #[cfg(target_os = "macos")]
        let drag_start_event = matches!(event, WindowEvent::PointerMoved { .. });
        #[cfg(not(target_os = "macos"))]
        let drag_start_event = matches!(event, WindowEvent::RedrawRequested);
        if drag_start_event && self.start_pending_page_drag(event_loop, window_id) {
            return;
        }
        if self.handle_native_drag(event_loop, window_id, &event) {
            return;
        }
        self.service_private_custody();
        if self.theme_editor_event(window_id, &event) {
            return;
        }
        if self.alembic_workshop_event(window_id, &event) {
            return;
        }
        if self.titlebar_event(event_loop, window_id, &event) {
            return;
        }
        if let (Some(adapter), Some(window)) = (self.a11y_adapter.as_mut(), self.window.as_ref())
            && window.id() == window_id
        {
            tracing::debug!(target: "turnstone::selfdrive", redraw = matches!(event, WindowEvent::RedrawRequested), "begin accessibility event delivery");
            if matches!(
                event,
                WindowEvent::Moved(_)
                    | WindowEvent::SurfaceResized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
            ) {
                adapter.update_window_bounds(window.as_ref());
            }
            if let WindowEvent::Focused(focused) = &event {
                adapter.update_window_focus(*focused);
            }
            tracing::debug!(target: "turnstone::selfdrive", "finished accessibility event delivery");
        }
        if self.window.as_ref().map(|w| w.id()) != Some(window_id) {
            if self.lens_windows.contains_key(&window_id) {
                self.lens_event(event_loop, window_id, event);
                self.drain_pending_windows(event_loop);
            }
            return;
        }
        match event {
            WindowEvent::Focused(focused) => {
                if !focused { self.chrome.cancel_history(); for p in self.renderers.settings.values_mut(){p.cancel_result_drag();} }
                self.primary_focused = focused;
                self.native_input_focus(0, focused);
                self.refresh_a11y_tree();
            },
            WindowEvent::ThemeChanged(_) => self.follow_system_preferences(),
            WindowEvent::Occluded(false) => {
                self.request_redraw();
            },
            WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.observe_physics_display_rate(true);
            },
            WindowEvent::CloseRequested => {
                self.cancel_content_pointer();
                #[cfg(feature = "audio")]
                if !self.can_close_recorders(|_, _| true) {
                    return;
                }
                if self.request_close_with_alembic_workshop() {
                    return;
                }
                if self.request_close_with_theme_editor() {
                    return;
                }
                self.act(Action::SaveSession);
                self.finish_session_saves();
                self.release_place_worker();
                event_loop.exit();
            },
            WindowEvent::SurfaceResized(size) => self.surface_resized(size),
            WindowEvent::ModifiersChanged(mods) => {
                self.ctrl = mods.state().control_key();
                self.alt = mods.state().alt_key();
                self.shift = mods.state().shift_key();
                self.meta = mods.state().meta_key();
                self.app.graph_runtimes.set_ctrl(mods.state().control_key());
                self.app.graph_runtimes.set_alt(mods.state().alt_key());
            },
            WindowEvent::PointerMoved {
                source: winit::event::PointerSource::Mouse,
                position,
                ..
            } => {
                self.cursor = (position.x as f32, position.y as f32);
                self.deliver_move(self.cursor.0, self.cursor.1);
                self.deliver_hover(self.cursor.0, self.cursor.1);
                self.update_host_file_drag(self.cursor.0, self.cursor.1);
                let graph_redraw = self
                    .surface_plan()
                    .into_iter()
                    .find(|surface| surface.rect.contains(self.cursor.0, self.cursor.1))
                    .and_then(|surface| match surface.kind {
                        crate::surface::SurfaceKind::Graph(pane) => {
                            Some(self.app.graph_pane_cursor_moved(
                                pane,
                                self.cursor.0 - surface.rect.x,
                                self.cursor.1 - surface.rect.y,
                            ))
                        },
                        _ => None,
                    })
                    .unwrap_or(false);
                if graph_redraw {
                    self.request_redraw();
                }
            },
            WindowEvent::PointerLeft {
                kind: winit::event::PointerKind::Mouse,
                ..
            } => { self.chrome.cancel_history(); self.reset_surface_cursor(); },
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * WHEEL_PAN_SCALE, y * WHEEL_PAN_SCALE),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32),
                    _ => return,
                };
                let (cx, cy) = self.cursor;
                self.deliver_wheel(cx, cy, dx, dy);
            },
            WindowEvent::PointerButton {
                state,
                button: winit::event::ButtonSource::Mouse(button),
                ..
            } => {
                let (x, y) = self.cursor;
                match state {
                    ElementState::Pressed => self.deliver_press(x, y, button),
                    ElementState::Released => self.deliver_release(x, y, button),
                }
            },

            WindowEvent::KeyboardInput { event, .. } => {
                self.deliver_window_key(
                    0,
                    super::super::keys::KeyStroke {
                        key: &event.logical_key,
                        text: event.text.as_deref(),
                        repeat: event.repeat,
                    },
                    event.state == ElementState::Pressed,
                );
            },
            WindowEvent::Ime(ime) => {
                super::super::controller_input::trace_native_ime(0, &ime);
                if self.app.user_agent_decision.is_open() {
                    if self.app.user_agent_decision.accepts_text()
                        && let Ime::Commit(s) = ime
                    {
                        self.act(Action::InsertAuthentication(s));
                    }
                    return;
                }
                if self.app.document_find.open {
                    if let Some(event) = cambium_winit::ime_event_from_winit(&ime) {
                        self.deliver_find_key(event);
                    }
                    return;
                }
                if !self.app.omnibar.open && self.deliver_window_ime(0, &ime) {
                    self.request_redraw();
                    return;
                }
                if !self.app.omnibar.open {
                    return;
                }
                if let Some(command) =
                    cambium_winit::ime_event_from_winit(&ime).and_then(|event| {
                        cambium::text_command_from_key(&event, cambium::TextFieldMode::SingleLine)
                    })
                {
                    self.act(Action::OmnibarEdit(command));
                }
            },
            // Native invalidations can arrive independently of the scenario
            // clock. Coalesce them, but never strand a queued GPU owner.
            WindowEvent::RedrawRequested
                if !self.native_frames.active() && self.defer_file_wait_frame() => {},
            WindowEvent::RedrawRequested => {
                self.observe_physics_display_rate(false);
                tracing::debug!(target: "turnstone::selfdrive", "begin render");
                let presented = self.render();
                tracing::debug!(target: "turnstone::selfdrive", "finished render; begin accessibility update");
                self.refresh_a11y_tree();
                tracing::debug!(target: "turnstone::selfdrive", "finished accessibility update; begin scenario tick");
                if presented {
                    self.scenario_pump(event_loop);
                }
                tracing::debug!(target: "turnstone::selfdrive", "finished scenario tick");
            },
            _ => {},
        }
        self.drain_pending_windows(event_loop);
    }
}
