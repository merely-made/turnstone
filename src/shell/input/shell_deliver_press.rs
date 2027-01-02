use super::*;

impl Shell {
    pub(in super::super) fn deliver_press(&mut self, x: f32, y: f32, button: MouseButton) {
        self.focus_from_keys = false;
        if self.chrome.area().is_some() {
            self.leave_frame_focus();
        }
        self.surface_pointer_buttons.0 |= surface_button_mask(button).0;
        self.window_mouse_input(
            0,
            None,
            (x, y),
            inker::PointerPhase::Down,
            surface_mouse_button(button),
        );
        if self.contributed_pointer.is_some() {
            return;
        }
        let chrome_intent = self
            .chrome
            .click(0, x, y, self.width.max(1), self.height.max(1))
            .into_iter()
            .next();
        tracing::debug!(
            x,
            y,
            ?button,
            ?chrome_intent,
            omnibar = self.app.omnibar.open,
            "physical pane press admission"
        );
        if matches!(chrome_intent,Some(crate::chrome_view::ChromeIntent::Named(_)))
            && let Some(intent)=self.chrome.start_button(None,x,y,button==MouseButton::Right){
            dispatch_primary_chrome_press(self,Some(intent));return;
        }
        if let Some(crate::chrome_view::ChromeIntent::Scope(
            cambium::scope_navigation::ScopeCommand::Navigate(direction),
        )) = &chrome_intent
            && let Some(history) = crate::panes::named::history::menu::Direction::from_scope(*direction)
        {
            match button {
                MouseButton::Left => self.chrome.start_history(history, None, x, y),
                MouseButton::Right => {
                    if let Some(id)=self.chrome.history_secondary(history){self.invoke_named(id);}
                    self.request_redraw();
                },
                _ => {},
            }
            return;
        }
        if let Some(crate::chrome_view::ChromeIntent::Activity(
            role,
            crate::panes::ActivityPlacement::Base,
        )) = chrome_intent
        {
            match button {
                MouseButton::Left => self.start_activity_drag(role, (x, y)),
                MouseButton::Right => {
                    self.chrome.activity_menu(role, Some(y));
                    self.request_redraw();
                },
                _ => {},
            }
            return;
        }
        if dispatch_primary_chrome_press(self, chrome_intent) {
            return;
        }
        if reject_primary_modal_press(self) {
            return;
        }
        let history_read_hit = self
            .app
            .history_page
            .open
            .then(|| self.app.history_page_read_pane())
            .flatten()
            .is_some_and(|read_pane| {
                self.surface_plan().iter().any(|s| {
                    s.kind == crate::surface::SurfaceKind::Pane(read_pane)
                        && x >= s.rect.x
                        && x < s.rect.x + s.rect.w
                        && y >= s.rect.y
                        && y < s.rect.y + s.rect.h
                })
            });
        if !history_read_hit && reject_primary_omnibar_press(self) {
            return;
        }
        if crate::history_page::input::covers(&self.app, (self.width, self.height), (x, y)) {
            return;
        }
        if button != MouseButton::Left {
            self.leave_frame_focus();
        }
        if button == MouseButton::Left
            && self.outer_press(0, (self.width.max(1), self.height.max(1)), x, y)
        {
            self.pointer_capture = None;
            self.request_redraw();
            return;
        }
        let plan = self.surface_plan();
        let hit = crate::surface::hit_test(&plan, self.app.focus, x, y);
        tracing::debug!(x, y, ?hit, "physical surface press selected");
        let native_context = hit.is_some_and(|h| {
            matches!(h.kind, crate::surface::SurfaceKind::Content(node)
            if self.content_sessions.get(&self.content_sessions.surface_session(node, h.id)).is_some_and(|c| matches!(
                c.route().decision.engine_id.as_str(),
                inker::routing::ENGINE_WELD_CHROMIUM | inker::routing::ENGINE_SCRYING_WEB)))
        });
        if button == MouseButton::Right
            && let Some(hit) = hit
            && let crate::surface::SurfaceKind::Pane(id) = hit.kind
            && let Some(cmd) = self
                .renderers
                .settings
                .get(&id)
                .and_then(|p| p.member_action(hit.local, None))
        {
            self.invoke_named(cmd);
            return;
        }
        if !native_context && dispatch_primary_context_press(self, button, hit, (x, y)) {
            return;
        }
        if button == MouseButton::Left
            && !history_read_hit
            && self.pointer_capture.is_none()
            && super::super::window_input::captured_mouse(&self.content_sessions.pool).is_none()
            && let Some((pane, divider, origin)) =
                workbench_resize_target(&self.app, &plan, hit, x, y)
        {
            self.app.active_pane = Some(pane);
            self.pointer_capture = Some(crate::surface::SurfaceKind::Pane(pane));
            self.wb_divider_drag = Some((divider, origin));
            self.request_redraw();
            return;
        }
        if let Some(hit) = dispatch_primary_press(self, hit, x, y, button) {
            match hit.kind {
                crate::surface::SurfaceKind::Content(_) => unreachable!(),
                crate::surface::SurfaceKind::Pane(id) => {
                    let on_history_read = self.app.history_page.open
                        && self.app.history_page_read_pane() == Some(id);
                    if !on_history_read {
                        self.app.active_pane = Some(id);
                    }
                    self.raise_shared_float(id);
                    if button == MouseButton::Left {
                        if let Some(pane) = self.renderers.contributed.get_mut(id) {
                            self.app.focus = crate::surface::FocusTarget::Pane(id);
                            pane.focus_at(hit.local.0, hit.local.1);
                            self.contributed_pointer = plan
                                .iter()
                                .find(|surface| surface.id == hit.id)
                                .copied()
                                .map(|surface| ContributedPointer {
                                    surface,
                                    generation: pane.generation(),
                                    window: 0,
                                });
                            pane.mouse_press(hit.local.0, hit.local.1);
                            self.sync_ime_allowed();
                            self.request_redraw();
                            return;
                        }
                        if !on_history_read && self.renderers.inline_mount(id).is_some() {
                            self.app.focus = crate::surface::FocusTarget::Pane(id);
                            self.input_window = 0;
                        }
                        match self.pane_content(id) {
                            Some(PaneContent::Trail | PaneContent::Comms) => {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let actions = match (dims, self.renderers.trail.get_mut(&id)) {
                                    (Some((rw, rh)), Some(pane)) => {
                                        pane.click(hit.local.0, hit.local.1, rw, rh)
                                    },
                                    _ => Vec::new(),
                                };
                                for action in actions {
                                    match action {
                                        crate::trail_pane::TrailPaneAction::Edited => {},
                                        crate::trail_pane::TrailPaneAction::Place(action) => {
                                            self.act(*action)
                                        },
                                        crate::trail_pane::TrailPaneAction::Navigate(url) => {
                                            self.act(Action::OpenAddress(url))
                                        },
                                        crate::trail_pane::TrailPaneAction::RecoverSession(id) => {
                                            if let Ok(id) = id.parse::<uuid::Uuid>() {
                                                self.act(Action::RecoverSession(
                                                    crate::panes::SessionId::from_uuid(id),
                                                ));
                                            }
                                        },
                                        crate::trail_pane::TrailPaneAction::Recover(id) => {
                                            match id.parse::<uuid::Uuid>() {
                                                Ok(id) => self.act(Action::RecoverDeletedNode(id)),
                                                Err(_) => self.app.note(
                                                    crate::observe::AppEvent::InteractionMissed {
                                                        what: "recover",
                                                        target: id,
                                                    },
                                                ),
                                            }
                                        },
                                    }
                                }
                            },
                            Some(PaneContent::Roster) => {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let actions = match (dims, self.renderers.roster.get_mut(&id)) {
                                    (Some((rw, rh)), Some(grid)) => {
                                        let actions = grid.click(hit.local.0, hit.local.1, rw, rh);
                                        self.app.roster_tab = grid.selected_tab().0;
                                        actions
                                    },
                                    _ => Vec::new(),
                                };
                                for action in actions {
                                    match action {
                                        crate::cambium_pane::RosterAction::Binding(intent) => {
                                            self.act(Action::SetPaneBinding(intent));
                                        },
                                        crate::cambium_pane::RosterAction::Part(id) => {
                                            self.app.graph_views.parts.choose(id);
                                            self.request_redraw()
                                        },
                                        crate::cambium_pane::RosterAction::Navigate(url) => {
                                            self.act(Action::OpenAddress(url))
                                        },
                                    }
                                }
                            },
                            Some(content) if content.uses_gloss_renderer() => {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let intents = match (dims, self.renderers.gloss.get_mut(&id)) {
                                    (Some((rw, rh)), Some(pane)) => {
                                        pane.press(&self.app, hit.local.0, hit.local.1, rw, rh)
                                    },
                                    _ => Vec::new(),
                                };
                                for intent in intents {
                                    match intent {
                                        crate::swatch_pane::SwatchIntent::Activate(
                                            crate::swatch_pane::SwatchActivate::Open(url),
                                        ) => self.act(Action::OpenAddress(url)),
                                        crate::swatch_pane::SwatchIntent::Activate(
                                            crate::swatch_pane::SwatchActivate::Switch(id),
                                        ) => self.act(Action::SelectScopeMere(id)),
                                        crate::swatch_pane::SwatchIntent::Activate(
                                            crate::swatch_pane::SwatchActivate::Recover(id),
                                        ) => self.act(Action::RecoverDeletedNode(id)),
                                        crate::swatch_pane::SwatchIntent::Validation(intent) => {
                                            self.act(intent.into_action(id));
                                        },
                                        crate::swatch_pane::SwatchIntent::Expand => {
                                            self.app.focus = crate::surface::FocusTarget::Graph(
                                                self.app.default_graph_pane(),
                                            );
                                        },
                                    }
                                }
                            },
                            Some(PaneContent::Inspector) => {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let intents = match (dims, self.renderers.inspector.get_mut(&id)) {
                                    (Some((rw, rh)), Some(pane)) => {
                                        pane.click(hit.local.0, hit.local.1, rw, rh)
                                    },
                                    _ => Vec::new(),
                                };
                                for intent in intents {
                                    match intent {
                                        crate::inspector_pane::InspectorIntent::RecordAction { source, admission, submission } => self.submit_inspector_record_action(id, source, admission, submission),
                                        crate::inspector_pane::InspectorIntent::ClipToKnot { offer } => {
                                            self.clip_document_to_knot(offer)
                                        },
                                        crate::inspector_pane::InspectorIntent::Binding(intent) => self.act(Action::SetPaneBinding(intent)),
                        crate::inspector_pane::InspectorIntent::NewResearchNote => self.act(Action::NewResearchNote),
                                        crate::inspector_pane::InspectorIntent::OpenResearchNote => self.act(Action::OpenResearchNote),
                                        crate::inspector_pane::InspectorIntent::ChooseResearchNote { choice } => self.act(Action::ChooseResearchNote { choice }),
                                        crate::inspector_pane::InspectorIntent::CaptureSourceDocument { target } => self.act(Action::CaptureSourceDocument { target }),
                                        crate::inspector_pane::InspectorIntent::InspectIdentity { source, keep_documents } => self.act(Action::InspectKeptIdentity { pane: id, source, keep_documents }),
                                        crate::inspector_pane::InspectorIntent::SetViewer {
                                            member,
                                            viewer,
                                        } => self.act(Action::SetViewerOverride { member, viewer }),
                                        crate::inspector_pane::InspectorIntent::PeekLinkedPage(target) => self.act(Action::FocusCard(crate::focus_card::Command::Peek(target))),
                                        crate::inspector_pane::InspectorIntent::ShowConnection(command) => self.act(Action::ShowConnection(command)),
                                    }
                                }
                            },
                            Some(PaneContent::Registered(kind))
                                if kind.as_str() == crate::panes::kind::TRANSCRIPT =>
                            {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let actions = match (dims, self.renderers.transcript.get_mut(&id)) {
                                    (Some((rw, rh)), Some(pane)) => {
                                        pane.click(hit.local.0, hit.local.1, rw, rh)
                                    },
                                    _ => Vec::new(),
                                };
                                for action in actions {
                                    match action {
                                        crate::transcript_pane::TranscriptPaneAction::Repeat(
                                            entry,
                                        ) => {
                                            self.act(Action::RepeatShellEntry(entry));
                                        },
                                    }
                                }
                            },
                            Some(PaneContent::Registered(kind))
                                if kind.as_str() == crate::panes::kind::ARRANGE =>
                            {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let intents = match (dims, self.renderers.arrange.get_mut(&id)) {
                                    (Some((rw, rh)), Some(pane)) => {
                                        pane.click(hit.local.0, hit.local.1, rw, rh)
                                    },
                                    _ => Vec::new(),
                                };
                                for intent in intents {
                                    if let Some(action) = intent.into_action() {
                                        self.act(action);
                                    }
                                }
                            },
                            Some(PaneContent::Registered(kind))
                                if crate::controls::places::editor(kind.as_str()) =>
                            {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                if let (Some((rw, rh)), Some(pane)) =
                                    (dims, self.renderers.settings.get_mut(&id))
                                {
                                    self.app.focus = crate::surface::FocusTarget::Pane(id);
                                    pane.click(hit.local.0, hit.local.1, rw, rh);
                                }
                            },
                            Some(PaneContent::Registered(kind))
                                if kind.as_str() == crate::panes::kind::PUBLISHING =>
                            {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                if let (Some((rw, rh)), Some(pane)) =
                                    (dims, self.renderers.publish.get_mut(&id))
                                {
                                    pane.click(hit.local.0, hit.local.1, rw, rh);
                                }
                            },
                            Some(PaneContent::Registered(kind))
                                if kind.as_str() == crate::panes::kind::SHARED_KNOT =>
                            {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                if let (Some((rw, rh)), Some(pane)) =
                                    (dims, self.renderers.shared_knot.get_mut(&id))
                                {
                                    pane.click(hit.local.0, hit.local.1, rw, rh);
                                }
                            },
                            Some(PaneContent::Registered(kind))
                                if kind.as_str() == crate::panes::kind::DEVICE_RECEIPTS =>
                            {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                if let (Some((rw, rh)), Some(pane)) =
                                    (dims, self.renderers.device_receipts.get_mut(&id))
                                {
                                    pane.click(hit.local.0, hit.local.1, rw, rh);
                                }
                            },
                            Some(PaneContent::Overmap(_)) => {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect.w.round().max(1.0) as u32,
                                        s.rect.h.round().max(1.0) as u32,
                                    )
                                });
                                let intents = match (dims, self.renderers.overmap.get_mut(&id)) {
                                    (Some((rw, rh)), Some(pane)) => {
                                        pane.click(hit.local.0, hit.local.1, rw, rh)
                                    },
                                    _ => Vec::new(),
                                };
                                for intent in intents {
                                    match intent {
                                        crate::swatch_pane::SwatchIntent::Activate(
                                            crate::swatch_pane::SwatchActivate::Open(url),
                                        ) => self.act(Action::OpenAddress(url)),
                                        crate::swatch_pane::SwatchIntent::Activate(
                                            crate::swatch_pane::SwatchActivate::Switch(id),
                                        ) => self.act(Action::SelectScopeMere(id)),
                                        crate::swatch_pane::SwatchIntent::Activate(
                                            crate::swatch_pane::SwatchActivate::Recover(id),
                                        ) => self.act(Action::RecoverDeletedNode(id)),
                                        crate::swatch_pane::SwatchIntent::Validation(intent) => {
                                            self.act(intent.into_action(id));
                                        },
                                        crate::swatch_pane::SwatchIntent::Expand => {
                                            self.app.focus = crate::surface::FocusTarget::Graph(
                                                self.app.default_graph_pane(),
                                            );
                                        },
                                    }
                                }
                            },
                            Some(PaneContent::Workbench) => {
                                let dims = plan.iter().find(|s| s.id == hit.id).map(|s| {
                                    (
                                        s.rect,
                                        (
                                            s.rect.w.round().max(1.0) as u32,
                                            s.rect.h.round().max(1.0) as u32,
                                        ),
                                    )
                                });
                                if let (Some((rect, (rw, rh))), Some(pane)) =
                                    (dims, self.renderers.workbench.get_mut(&id))
                                {
                                    let (lx, ly) = hit.local;
                                    if !on_history_read
                                        && let Some(div) = pane.tiling().divider_at(lx, ly).cloned()
                                    {
                                        self.wb_divider_drag = Some((div, (rect.x, rect.y)));
                                    } else if !on_history_read
                                        && let Some(member) = pane.tab_at(lx, ly, rw, rh)
                                    {
                                        self.app.focus = crate::surface::FocusTarget::Pane(id);
                                        self.app.remember_reading(self.app.read_target(id, member));
                                        self.wb_tab_drag = Some((id, member));
                                    } else {
                                        let member = pane
                                            .tiling()
                                            .cell_at(lx, ly)
                                            .and_then(|cell| cell.active_member());
                                        if !on_history_read && !pane.is_close_at(lx, ly) {
                                            self.app.focus = crate::surface::FocusTarget::Pane(id);
                                            self.app.active_pane = Some(id);
                                            if let Some(view) = member {
                                                self.app.remember_reading(
                                                    self.app.read_target(id, view),
                                                );
                                            }
                                        }
                                        let actions = self.pane_click_actions(
                                            id,
                                            &PaneContent::Workbench,
                                            (lx, ly),
                                            (rw, rh),
                                        );
                                        for action in actions {
                                            self.act(action);
                                        }
                                    }
                                }
                            },
                            _ => {},
                        }
                    }
                    self.sync_ime_allowed();
                    self.request_redraw();
                    return;
                },
                crate::surface::SurfaceKind::Divider(index) => {
                    let area = Rect::full(self.width.max(1), self.height.max(1));
                    let tiling =
                        crate::pane::place_panes(&self.app.frisket, area, self.app.maximized);
                    self.divider_drag = tiling.dividers.into_iter().find(|d| d.index == index);
                    self.request_redraw();
                    return;
                },
                crate::surface::SurfaceKind::Graph(pane) => {
                    self.raise_shared_float(pane);
                    self.app.focus = crate::surface::FocusTarget::Graph(pane);
                    if let Some(button) = pointer_button(button)
                        && self
                            .app
                            .graph_pane_pointer_down(pane, button, hit.local.0, hit.local.1)
                    {
                        self.request_redraw();
                    }
                },
                crate::surface::SurfaceKind::Chrome
                | crate::surface::SurfaceKind::Frame
                | crate::surface::SurfaceKind::FloatFrame(_) => {},
            }
        }
    }
}
