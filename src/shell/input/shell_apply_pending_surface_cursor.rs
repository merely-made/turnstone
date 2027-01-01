use super::*;

impl Shell {
    pub(in super::super) fn apply_pending_surface_cursor(&mut self) {
        let shape = self.hovered_surface.and_then(|node| {
            if self
                .content_sessions
                .get(&node)
                .is_some_and(|content| content.cue_surface().is_some())
            {
                self.content_sessions.cue_cursors.remove(&node)
            } else {
                self.content_sessions
                    .surface_mut(&node)
                    .and_then(|producer| producer.poll_cursor_shape())
            }
        });
        if let (Some(shape), Some(window)) = (shape, self.window.as_ref()) {
            let icon = surface_cursor_icon(shape);
            window.set_cursor_visible(icon.is_some());
            if let Some(icon) = icon {
                window.set_cursor(icon.into());
            }
            if let Some(node) = self.hovered_surface {
                self.app
                    .note(crate::observe::AppEvent::SurfaceCursorChanged {
                        node,
                        shape: surface_cursor_label(shape),
                    });
                self.run_effects(Vec::new());
            }
        }
    }

    pub(in super::super) fn reset_surface_cursor(&mut self) {
        let preview_changed = self.app.set_link_preview(None);
        if self.hovered_surface.take().is_none() && !preview_changed {
            return;
        }
        if let Some(window) = self.window.as_ref() {
            window.set_cursor_visible(true);
            window.set_cursor(CursorIcon::Default.into());
        }
        if preview_changed {
            self.request_redraw();
        }
    }

    pub(in super::super) fn deliver_release(&mut self, x: f32, y: f32, button: MouseButton) {
        self.surface_pointer_buttons.0 &= !surface_button_mask(button).0;
        let std::ops::ControlFlow::Continue(captured) =
            dispatch_primary_release(self, x, y, button)
        else {
            return;
        };
        if button == MouseButton::Left && let Some(intent) = self.chrome.release_history(None,x,y) {
            dispatch_primary_chrome_press(self, Some(intent));
            return;
        }
        if captured.is_none()
            && button == MouseButton::Left
            && self.outer_release(0, (self.width.max(1), self.height.max(1)), x, y)
        {
            self.request_redraw();
            return;
        }
        if button == MouseButton::Left
            && let Some(id) = self
                .renderers
                .settings
                .iter()
                .find_map(|(id, v)| (v.dragging_result() || v.pressing_member()).then_some(*id))
        {
            let plan = self.surface_plan();
            let local = crate::surface::hit_test(&plan, self.app.focus, x, y)
                .filter(|hit| hit.kind == crate::surface::SurfaceKind::Pane(id))
                .map(|hit| hit.local);
            if let Some(pane) = self.renderers.settings.get_mut(&id) {
                if pane.pressing_member() {
                    if let Some(cmd) = pane.release_member(local) {
                        self.invoke_named(cmd);
                    }
                } else {
                    pane.drop_result(local);
                }
            }
            self.request_redraw();
            return;
        }
        let graph_capture = match captured {
            Some(crate::surface::SurfaceKind::Graph(pane)) => Some(pane),
            _ => None,
        };
        if let Some(crate::surface::SurfaceKind::Pane(pane)) = captured
            && let Some((local_x, local_y)) = self.surface_plan().into_iter().find_map(|surface| {
                (surface.kind == crate::surface::SurfaceKind::Pane(pane))
                    .then_some((x - surface.rect.x, y - surface.rect.y))
            })
            && let Some(surface) = self.renderers.contributed.get_mut(pane)
        {
            if button == MouseButton::Left {
                if surface.mouse_release(local_x, local_y)
                    == crate::contributed_surface::SurfaceRequest::Redraw
                {
                    self.request_redraw();
                }
            }
            return;
        }
        if self.wb_divider_drag.take().is_some() {
            self.act(Action::SaveSession);
            return;
        }
        if let Some((pane, dragged)) = self.wb_tab_drag.take() {
            self.finish_wb_tab_gesture(pane, dragged, x, y);
            return;
        }
        if self.divider_drag.take().is_some() {
            self.act(Action::SaveSession);
            return;
        }
        if let Some(pane) = graph_capture
            && let Some(button) = pointer_button(button)
            && let Some((local_x, local_y)) = self.surface_plan().into_iter().find_map(|surface| {
                (surface.kind == crate::surface::SurfaceKind::Graph(pane))
                    .then_some((x - surface.rect.x, y - surface.rect.y))
            })
        {
            if self.release_graph_pointer(pane, button, local_x, local_y) {
                self.request_redraw();
            }
            if let Some(request) = self.app.graph_pane_take_context_request(pane) {
                let selected = self.app.graph_views.selected_members(pane);
                if let Some(member) = request
                    .node
                    .filter(|member| !selected.is_some_and(|held| held.contains(member)))
                {
                    self.app.graph_pane_select_member(pane, member);
                }
                self.act(Action::OmnibarOpenAt {
                    at: (x, y),
                    link: None,
                });
            }
        }
    }

    pub(in super::super) fn release_graph_pointer(
        &mut self,
        pane: crate::panes::PaneId,
        button: cartography::canvas::PointerButton,
        x: f32,
        y: f32,
    ) -> bool {
        let graph = self.app.graph_for_pane(pane);
        let before = graph
            .and_then(|g| self.app.graph_runtimes.canvas(g))
            .map(|c| c.fold_records().to_vec());
        let mosaic_before = graph
            .and_then(|g| self.app.graph_runtimes.canvas(g))
            .and_then(|c| c.cartography_geometry().mosaic().cloned());
        if self.ctrl || self.shift || self.alt || self.meta {
            self.app
                .reading
                .scope
                .activation
                .entry(pane)
                .or_default()
                .cancel();
        }
        let handled = self.app.graph_pane_pointer_up(pane, button, x, y);
        let mosaic_after = graph
            .and_then(|g| self.app.graph_runtimes.canvas(g))
            .and_then(|c| c.cartography_geometry().mosaic().cloned());
        if mosaic_before != mosaic_after {
            self.app.mark_graph_scene_changed(pane);
        }
        if let Some(graph) = graph {
            let after = self
                .app
                .graph_runtimes
                .canvas(graph)
                .map(|c| c.fold_records().to_vec());
            if before != after {
                self.save_graph_folds(graph);
            }
        }
        if let Some((graph, instance, member)) = self.app.reading.scope.read_request.take()
            && self
                .app
                .graph_runtimes
                .get(graph)
                .is_some_and(|runtime| runtime.instance == instance)
        {
            self.app.active_pane = Some(pane);
            let effects = self.app.read_member_in_graph(graph, member);
            self.run_effects(effects);
        }
        handled
    }

    pub(in super::super) fn deliver_native_touch(
        &mut self,
        window: u64,
        event: &winit::event::WindowEvent,
    ) -> bool {
        use inker::PointerPhase;
        use winit::event::{ButtonSource, ElementState, PointerKind, PointerSource, WindowEvent};

        let (id, phase, position, force) = match event {
            WindowEvent::PointerButton {
                button: ButtonSource::Touch { finger_id, force },
                state,
                position,
                ..
            } => (
                finger_id,
                if *state == ElementState::Pressed {
                    PointerPhase::Down
                } else {
                    PointerPhase::Up
                },
                Some(*position),
                *force,
            ),
            WindowEvent::PointerMoved {
                source: PointerSource::Touch { finger_id, force },
                position,
                ..
            } => (finger_id, PointerPhase::Move, Some(*position), *force),
            WindowEvent::PointerLeft {
                kind: PointerKind::Touch(id),
                position,
                ..
            } => (id, PointerPhase::Cancel, *position, None),
            _ => return false,
        };
        let pos = position.unwrap_or_default();
        let pressure = force
            .map(|f| f.normalized(None) as f32)
            .filter(|p| p.is_finite())
            .map(|p| p.clamp(0.0, 1.0));
        self.deliver_touch_contact_in(
            window,
            id.into_raw() as u64,
            phase,
            pos.x as f32,
            pos.y as f32,
            pressure,
            None,
        );
        true
    }

    pub(in super::super) fn deliver_touch_contact(
        &mut self,
        host_id: u64,
        phase: inker::PointerPhase,
        x: f32,
        y: f32,
        pressure: Option<f32>,
        altitude_angle: Option<f32>,
    ) {
        self.deliver_touch_contact_in(0, host_id, phase, x, y, pressure, altitude_angle);
    }

    pub(in super::super) fn deliver_touch_contact_in(
        &mut self,
        window: u64,
        host_id: u64,
        phase: inker::PointerPhase,
        x: f32,
        y: f32,
        pressure: Option<f32>,
        altitude_angle: Option<f32>,
    ) {
        if self.touch_input.reject_modal(
            &mut self.content_sessions.pool,
            window,
            self.app.user_agent_decision.is_open(),
        ) {
            return;
        }
        if window == 0 {
            use inker::PointerPhase::*;
            let finger = Some(host_id);
            match phase {
                Down if self.chrome.history_menu_shown() => {
                    let intent = self.chrome.click(0,x,y,self.width.max(1),self.height.max(1))
                        .into_iter().next();
                    dispatch_primary_chrome_press(self,intent);
                    return;
                }
                Down if !self.chrome.has_menu() => {
                    if self.chrome.start_button(finger,x,y,false).is_some(){return;}
                    if let Some(direction) = self.chrome.history_at(x,y) {
                        self.chrome.start_history(direction,finger,x,y);
                        return;
                    }
                }
                Move if self.chrome.move_history(finger,x,y) => return,
                Up | Cancel if self.chrome.move_history(finger,x,y) => {
                    if matches!(phase,Cancel) { self.chrome.cancel_history(); }
                    if let Some(intent) = self.chrome.release_history(finger,x,y) {
                        dispatch_primary_chrome_press(self, Some(intent));
                    }
                    return;
                }
                _=>{}
            }
        }
        self.sync_content_placements();
        let plan = self.input_plan(window);
        {
            use inker::PointerPhase::*;
            let hit = crate::surface::hit_test(&plan, self.app.focus, x, y);
            let finger = host_id as u64;
            if phase == Down
                && let Some(hit) = hit
                && let crate::surface::SurfaceKind::Pane(id) = hit.kind
                && self
                    .renderers
                    .settings
                    .get_mut(&id)
                    .is_some_and(|p| p.start_touch(finger, hit.local))
            {
                return;
            }
            if let Some((id, pane)) = self
                .renderers
                .settings
                .iter_mut()
                .find(|(_, p)| p.member_touch(finger))
            {
                let at = hit
                    .filter(|h| h.kind == crate::surface::SurfaceKind::Pane(*id))
                    .map(|h| h.local);
                match phase {
                    Move => pane.member_motion(at),
                    Up => {
                        if let Some(cmd) = pane.release_member(at) {
                            self.invoke_named(cmd)
                        }
                    },
                    Cancel => {
                        pane.cancel_result_drag();
                    },
                    _ => {},
                }
                return;
            }
        }
        if self.touch_input.deliver(
            &mut self.content_sessions.pool,
            &plan,
            self.app.focus,
            window,
            host_id,
            phase,
            inker::PhysicalPosition { x, y },
            pressure,
            altitude_angle,
            inker::KeyboardModifiers {
                shift: self.shift,
                ctrl: self.ctrl,
                alt: self.alt,
                meta: self.meta,
            },
        ) {
            self.request_redraw();
        }
    }
}
