use super::*;

impl LensWindow {
    pub(in super::super) fn surface_resized(&mut self, size: PhysicalSize<u32>) {
        self.a11y.update_window_bounds(self.window.as_ref());
        self.width = size.width.max(1);
        self.height = size.height.max(1);
        if let Some(host) = self.host.as_mut() {
            host.resize(self.width, self.height);
        }
        self.window.request_redraw();
    }
}

impl Shell {
    pub(in super::super) fn lens_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        id: WindowId,
        event: WindowEvent,
    ) {
        let Some(lens) = self.lens_windows.get(&id) else {
            return;
        };
        let (window, position) = (lens.ordinal as u64 + 1, lens.cursor);
        let mouse_delivered = if let WindowEvent::PointerButton {
            state,
            button: winit::event::ButtonSource::Mouse(button),
            ..
        } = &event
        {
            let phase = match state {
                ElementState::Pressed => inker::PointerPhase::Down,
                ElementState::Released => inker::PointerPhase::Up,
            };
            let appearance = if phase == inker::PointerPhase::Up
                && super::super::input::surface_mouse_button(*button)
                    .is_some_and(super::super::window_input::lens_button)
                && self.contributed_pointer.is_none()
            {
                super::super::window_input::captured_mouse(&self.content_sessions.pool).filter(
                    |appearance| {
                        self.content_sessions
                            .pool
                            .placement(appearance)
                            .is_some_and(|p| p.window == window)
                    },
                )
            } else {
                None
            };
            if appearance.is_some() {
                self.sync_content_placements();
            }
            self.window_mouse_input(
                window,
                appearance,
                position,
                phase,
                super::super::input::surface_mouse_button(*button),
            )
        } else {
            false
        };
        let Some(lens) = self.lens_windows.get_mut(&id) else {
            return;
        };
        if matches!(
            event,
            WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }
        ) {
            lens.a11y.update_window_bounds(lens.window.as_ref());
        }
        if let WindowEvent::Focused(focused) = &event {
            lens.focused = *focused;
            lens.a11y.update_window_focus(*focused);
            let window = lens.ordinal as u64 + 1;
            self.native_input_focus(window, *focused);
            self.refresh_a11y_tree();
            return;
        }
        match event {
            WindowEvent::ModifiersChanged(mods) => {
                self.ctrl = mods.state().control_key();
                self.alt = mods.state().alt_key();
                self.shift = mods.state().shift_key();
                self.meta = mods.state().meta_key();
                return;
            },
            WindowEvent::KeyboardInput { event, .. } => {
                let window = lens.ordinal as u64 + 1;
                self.deliver_window_key(
                    window,
                    super::super::keys::KeyStroke {
                        key: &event.logical_key,
                        text: event.text.as_deref(),
                        repeat: event.repeat,
                    },
                    event.state == ElementState::Pressed,
                );
                return;
            },
            WindowEvent::Ime(ime) => {
                let window = lens.ordinal as u64 + 1;
                super::super::controller_input::trace_native_ime(window, &ime);
                if self.deliver_window_ime(window, &ime) {
                    self.request_redraw();
                }
                return;
            },
            WindowEvent::CloseRequested => {
                let ordinal = lens.ordinal;
                #[cfg(feature = "audio")]
                if !self.can_close_recorders(|_, slot| slot == ordinal + 1) {
                    return;
                }
                self.bind_lens_capture();
                if self.pending_lens_capture_window == Some(id) {
                    let generation = self
                        .lens_windows
                        .get(&id)
                        .and_then(|lens| lens.host.as_ref())
                        .map_or(0, |host| host.core().generation());
                    self.refuse_window_capture(
                        ordinal as u64 + 1,
                        cambium_rootstock::CaptureRefusal::SurfaceUnavailable {
                            generation,
                            error: "capture target Lens closed".into(),
                        },
                    );
                }
                self.native_input_focus(ordinal as u64 + 1, false);
                self.retire_render_receivers(ordinal as u64 + 1);
                self.window_focus.remove(&(ordinal as u64 + 1));
                self.native_frames.cancel(id);
                self.lens_windows.remove(&id);
                self.outer_frames.borrow_mut().remove(&(ordinal + 1));
                let closed_panes: Vec<_> = self
                    .app
                    .lenses
                    .get(ordinal)
                    .and_then(Option::as_ref)
                    .map(|space| space.iter_leaves().map(|(id, _, _)| id).collect())
                    .unwrap_or_default();
                if let Some(space) = self.app.lenses.get_mut(ordinal) {
                    *space = None;
                }
                if let Some(blueprint) = self.app.lens_blueprints.get_mut(ordinal) {
                    *blueprint = None;
                }
                for pane in closed_panes {
                    self.evict_pane_renderer(pane);
                }
                self.app.window_count = 1 + self.lens_windows.len();
                self.app.note(crate::observe::AppEvent::WindowClosed);
                self.act(Action::SaveSession);
                return;
            },
            WindowEvent::SurfaceResized(size) => {
                lens.surface_resized(size);
                return;
            },
            WindowEvent::RedrawRequested => {
                tracing::debug!(target: "turnstone::selfdrive", window, "begin lens render");
                let presented = self.render_lens(id);
                tracing::debug!(target: "turnstone::selfdrive", window, presented, "finished lens render");
                self.refresh_a11y_tree();
                if presented {
                    self.scenario_pump(event_loop);
                }
                return;
            },
            WindowEvent::PointerButton {
                state: ElementState::Pressed,
                button: winit::event::ButtonSource::Mouse(button),
                ..
            } if super::super::input::surface_mouse_button(button)
                .is_some_and(super::super::window_input::lens_button) =>
            {
                let (x, y) = lens.cursor;
                let (lw, lh, ordinal) = (lens.width, lens.height, lens.ordinal);
                if button != MouseButton::Left {
                    self.leave_frame_focus();
                }
                if reject_lens_pane_press(self) {
                    return;
                }
                if button == MouseButton::Left
                    && self.outer_press(ordinal + 1, (lw.max(1), lh.max(1)), x, y)
                {
                    if let Some(lens) = self.lens_windows.get(&id) {
                        lens.window.request_redraw();
                    }
                    return;
                }
                let plan = self.lens_plan(ordinal, lw, lh);
                self.sync_content_placements();
                if let Some(hit) = lens_press_hit(
                    &self.content_sessions.pool,
                    ordinal as u64 + 1,
                    &plan,
                    crate::surface::FocusTarget::Graph(self.app.default_graph_pane()),
                    inker::PhysicalPosition { x, y },
                ) {
                    match hit.kind {
                        crate::surface::SurfaceKind::Pane(pid) => {
                            if button == MouseButton::Right
                                && let Some(cmd) = self
                                    .renderers
                                    .settings
                                    .get(&pid)
                                    .and_then(|p| p.member_action(hit.local, None))
                            {
                                self.invoke_named(cmd);
                                return;
                            }
                            if button != MouseButton::Left {
                                return;
                            }
                            self.app.active_pane = Some(pid);
                            self.app.raise_floating_pane(pid);
                            if let Some(pane) = self.renderers.contributed.get_mut(pid) {
                                self.app.focus = crate::surface::FocusTarget::Pane(pid);
                                self.pointer_capture = Some(SurfaceKind::Pane(pid));
                                self.contributed_pointer = plan
                                    .iter()
                                    .find(|surface| surface.id == hit.id)
                                    .copied()
                                    .map(|surface| super::super::input::ContributedPointer {
                                        surface,
                                        generation: pane.generation(),
                                        window: ordinal as u64 + 1,
                                    });
                                pane.focus_at(hit.local.0, hit.local.1);
                                pane.mouse_press(hit.local.0, hit.local.1);
                                self.sync_ime_allowed();
                                self.request_redraw();
                                return;
                            }
                            if let Some(content) = self.lens_pane_content(ordinal, pid) {
                                if self.renderers.inline_mount(pid).is_some() {
                                    self.app.focus = crate::surface::FocusTarget::Pane(pid);
                                    self.input_window = ordinal as u64 + 1;
                                }
                                let dims = plan
                                    .iter()
                                    .find(|s| s.id == hit.id)
                                    .map(|s| {
                                        (
                                            s.rect.w.round().max(1.0) as u32,
                                            s.rect.h.round().max(1.0) as u32,
                                        )
                                    })
                                    .unwrap_or((lw, lh));
                                let actions =
                                    self.pane_click_actions(pid, &content, hit.local, dims);
                                for action in actions {
                                    self.act(action);
                                }
                            }
                            self.sync_ime_allowed();
                            self.request_redraw();
                            return;
                        },
                        crate::surface::SurfaceKind::Content(_) => {
                            self.sync_content_placements();
                            let hit = super::super::window_input::content_press_target(
                                &mut self.app.focus,
                                &self.content_sessions.pool,
                                ordinal as u64 + 1,
                                inker::PhysicalPosition { x, y },
                                hit,
                            );
                            self.app.remember_focused_reading();
                            self.pointer_capture = Some(hit.kind);
                            self.content_mouse(
                                hit.id,
                                hit.local,
                                inker::PointerPhase::Down,
                                super::super::input::surface_mouse_button(button),
                            );
                            if let Some(lens) = self.lens_windows.get_mut(&id) {
                                lens.window.request_redraw();
                            }
                            return;
                        },
                        crate::surface::SurfaceKind::Divider(index)
                            if button == MouseButton::Left =>
                        {
                            if let Some(Some(space)) = self.app.lenses.get(ordinal) {
                                let area = Rect::full(lw, lh);
                                let tiling = crate::pane::place_panes(space, area, None);
                                self.lens_divider_drag = tiling
                                    .dividers
                                    .into_iter()
                                    .find(|d| d.index == index)
                                    .map(|d| (ordinal, d));
                            }
                            return;
                        },
                        _ => {},
                    }
                }
            },
            WindowEvent::PointerMoved {
                source: winit::event::PointerSource::Mouse,
                position,
                ..
            } => {
                let (x, y) = (position.x as f32, position.y as f32);
                lens.cursor = (x, y);
                let ordinal = lens.ordinal;
                let (lw, lh) = (lens.width, lens.height);
                if let Some(pid) = self
                    .renderers
                    .settings
                    .iter()
                    .find_map(|(id, p)| p.pressing_member().then_some(*id))
                {
                    let plan = self.lens_plan(ordinal, lw, lh);
                    let local = crate::surface::hit_test(&plan, self.app.focus, x, y)
                        .filter(|h| h.kind == crate::surface::SurfaceKind::Pane(pid))
                        .map(|h| h.local);
                    if let Some(p) = self.renderers.settings.get_mut(&pid) {
                        p.member_motion(local);
                    }
                }
                if self.move_contributed_pointer(ordinal as u64 + 1, x, y) {
                    return;
                }
                if let Some(appearance) =
                    super::super::window_input::captured_mouse(&self.content_sessions.pool)
                    && let Some(placement) = self.content_sessions.pool.placement(&appearance)
                    && placement.window == ordinal as u64 + 1
                {
                    let scale = placement.scale_factor;
                    let local = (x - placement.rect.x * scale, y - placement.rect.y * scale);
                    self.content_mouse(appearance, local, inker::PointerPhase::Move, None);
                    return;
                }
                if self.outer_move(ordinal + 1, x, y) {
                    if let Some(lens) = self.lens_windows.get(&id) {
                        lens.window.request_redraw();
                    }
                    return;
                }
                if let Some((ord, drag)) = self.lens_divider_drag.clone() {
                    let split = crate::pane::cambium_split(drag.axis, drag.ratio);
                    let ratio =
                        split.ratio_at(drag.area.w, drag.area.h, x - drag.area.x, y - drag.area.y);
                    self.act(Action::SetSplitRatio {
                        space: crate::action::SpaceRef::Lens(ord),
                        path: drag.path,
                        ratio,
                    });
                    if let Some(lens) = self.lens_windows.get_mut(&id) {
                        lens.window.request_redraw();
                    }
                    return;
                }
            },
            WindowEvent::PointerButton {
                state: ElementState::Released,
                button: winit::event::ButtonSource::Mouse(button),
                ..
            } if super::super::input::surface_mouse_button(button)
                .is_some_and(super::super::window_input::lens_button) =>
            {
                let (cursor, ordinal, lw, lh) =
                    (lens.cursor, lens.ordinal, lens.width, lens.height);
                if button == MouseButton::Left
                    && let Some(pid) = self.renderers.settings.iter().find_map(|(pid, v)| {
                        (v.pressing_member() || v.dragging_result()).then_some(*pid)
                    })
                {
                    let plan = self.lens_plan(ordinal, lw, lh);
                    let local = crate::surface::hit_test(&plan, self.app.focus, cursor.0, cursor.1)
                        .filter(|h| h.kind == crate::surface::SurfaceKind::Pane(pid))
                        .map(|h| h.local);
                    if let Some(p) = self.renderers.settings.get_mut(&pid) {
                        if p.pressing_member() {
                            if let Some(cmd) = p.release_member(local) {
                                self.invoke_named(cmd)
                            }
                        } else {
                            p.drop_result(local)
                        }
                    }
                    self.request_redraw();
                    return;
                }
                if dispatch_lens_pane_release(self, ordinal as u64 + 1, cursor, button) {
                    return;
                }
                if mouse_delivered {
                    return;
                }
                if button == MouseButton::Left
                    && self.outer_release(ordinal + 1, (lw.max(1), lh.max(1)), cursor.0, cursor.1)
                {
                    if let Some(lens) = self.lens_windows.get(&id) {
                        lens.window.request_redraw();
                    }
                    return;
                }
                if self.lens_divider_drag.take().is_some() {
                    self.act(Action::SaveSession);
                    return;
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (
                        x * cartography::canvas::WHEEL_PAN_SCALE,
                        y * cartography::canvas::WHEEL_PAN_SCALE,
                    ),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32),
                    _ => return,
                };
                let (x, y) = lens.cursor;
                let (lw, lh, ordinal) = (lens.width, lens.height, lens.ordinal);
                match self.chrome.route_research_wheel(
                    &self.app,
                    ordinal + 1,
                    x,
                    y,
                    dy,
                    lw.max(1),
                    lh.max(1),
                ) {
                    crate::chrome_view::ResearchWheel::Outside => {},
                    route => {
                        if let crate::chrome_view::ResearchWheel::Advance(delta) = route {
                            self.act(Action::OmnibarMove(delta));
                        }
                        if let Some(lens) = self.lens_windows.get(&id) {
                            lens.window.request_redraw();
                        }
                        return;
                    },
                }
                let plan = self.lens_plan(ordinal, lw, lh);
                if let Some(hit) = crate::surface::hit_test(&plan, self.app.focus, x, y)
                    && let crate::surface::SurfaceKind::Content(node) = hit.kind
                {
                    self.content_wheel(ordinal as u64 + 1, hit.id, node, hit.local, (dx, dy));
                    if let Some(lens) = self.lens_windows.get(&id) {
                        lens.window.request_redraw();
                    }
                    return;
                }
                if self.lens_pane_wheel(ordinal as u64 + 1, x, y, dx, dy) {
                    return;
                }
            },
            _ => {},
        }
        let Some(lens) = self.lens_windows.get(&id) else {
            return;
        };
        let (lw, lh, ordinal, cursor, captured) = (
            lens.width,
            lens.height,
            lens.ordinal,
            lens.cursor,
            lens.pointer_graph,
        );
        let plan = self.lens_plan(ordinal, lw, lh);
        let graph_local = |pane: PaneId, x: f32, y: f32| {
            plan.iter()
                .find(|surface| surface.kind == SurfaceKind::Graph(pane))
                .map(|surface| (x - surface.rect.x, y - surface.rect.y))
        };
        let mut redraw = false;
        match event {
            WindowEvent::PointerMoved {
                source: winit::event::PointerSource::Mouse,
                position,
                ..
            } => {
                let (x, y) = (position.x as f32, position.y as f32);
                let pane = captured.or_else(|| {
                    crate::surface::hit_test(
                        &plan,
                        crate::surface::FocusTarget::Graph(self.app.default_graph_pane()),
                        x,
                        y,
                    )
                    .and_then(|hit| match hit.kind {
                        SurfaceKind::Graph(pane) => Some(pane),
                        _ => None,
                    })
                });
                if let Some((pane, (local_x, local_y))) =
                    pane.and_then(|pane| graph_local(pane, x, y).map(|local| (pane, local)))
                {
                    redraw = self.app.graph_pane_cursor_moved(pane, local_x, local_y);
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (
                        x * cartography::canvas::WHEEL_PAN_SCALE,
                        y * cartography::canvas::WHEEL_PAN_SCALE,
                    ),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32),
                    _ => return,
                };
                if let Some(hit) = crate::surface::hit_test(
                    &plan,
                    crate::surface::FocusTarget::Graph(self.app.default_graph_pane()),
                    cursor.0,
                    cursor.1,
                ) && let SurfaceKind::Graph(pane) = hit.kind
                {
                    redraw = self.app.graph_pane_wheel(pane, dx, dy);
                }
            },
            WindowEvent::PointerButton {
                state,
                button: winit::event::ButtonSource::Mouse(button),
                ..
            } => {
                if let Some(button) = pointer_button(button) {
                    let pane = match state {
                        ElementState::Pressed => crate::surface::hit_test(
                            &plan,
                            crate::surface::FocusTarget::Graph(self.app.default_graph_pane()),
                            cursor.0,
                            cursor.1,
                        )
                        .and_then(|hit| match hit.kind {
                            SurfaceKind::Graph(pane) => Some(pane),
                            _ => None,
                        }),
                        ElementState::Released => self
                            .lens_windows
                            .get_mut(&id)
                            .and_then(|lens| lens.pointer_graph.take()),
                    };
                    if let Some((pane, (local_x, local_y))) = pane.and_then(|pane| {
                        graph_local(pane, cursor.0, cursor.1).map(|local| (pane, local))
                    }) {
                        redraw = match state {
                            ElementState::Pressed => {
                                self.raise_shared_float(pane);
                                let handled = self
                                    .app
                                    .graph_pane_pointer_down(pane, button, local_x, local_y);
                                self.app.focus = crate::surface::FocusTarget::Graph(pane);
                                if let Some(lens) = self.lens_windows.get_mut(&id) {
                                    lens.pointer_graph = Some(pane);
                                }
                                handled
                            },
                            ElementState::Released => {
                                self.release_graph_pointer(pane, button, local_x, local_y)
                            },
                        };
                    }
                }
            },
            _ => {},
        }
        if redraw {
            if let Some(lens) = self.lens_windows.get_mut(&id) {
                lens.window.request_redraw();
            }
        }
    }
}
