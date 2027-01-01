use super::*;

impl Shell {
    pub(super) fn submit_inspector_record_action(
        &mut self,
        pane: crate::panes::PaneId,
        source: crate::panes::PaneId,
        admission: uuid::Uuid,
        submission: cambium::SurfaceActionSubmission,
    ) {
        let current = self.app.followed_actions(pane).is_some_and(
            |(current_source, current_admission, actions)| {
                current_source == source
                    && current_admission == admission
                    && actions.target == submission.target
            },
        );
        let result = if current {
            self.renderers
                .contributed
                .get_mut(source)
                .ok_or_else(|| "The graph pane closed.".to_string())
                .and_then(|pane| pane.session_mut().submit_action(submission))
        } else {
            Err("The record changed. Reopen the action.".into())
        };
        if let Some(pane) = self.renderers.inspector.get_mut(&pane) {
            pane.record_action_status(match result {
                Ok(()) => "Requesting action from owner…".into(),
                Err(reason) => reason,
            });
        }
        self.request_redraw();
    }
    pub(super) fn refresh_followed_surface_actions(&mut self) {
        let inspectors: Vec<_> = self.renderers.inspector.keys().copied().collect();
        let sources: std::collections::HashSet<_> = inspectors
            .into_iter()
            .filter_map(|inspector| self.app.followed_record_source(inspector))
            .collect();
        let mut changed = false;
        for source in sources {
            let refreshed = self.renderers.contributed.get_mut(source).map(|pane| {
                let redraw = pane.refresh_viewport();
                (
                    pane.session().published_record(),
                    pane.session().published_actions(),
                    redraw,
                )
            });
            if let Some((record, actions, redraw)) = refreshed {
                changed |= self.app.publish_surface_record(source, record);
                changed |= self.app.publish_surface_actions(source, actions);
                changed |= redraw;
            }
        }
        if changed {
            self.request_redraw();
        }
    }

    pub(super) fn surface_plan(&self) -> Vec<crate::surface::Surface> {
        let frame = self
            .app
            .blueprint_space(crate::action::SpaceRef::Primary)
            .is_none()
            .then(|| {
                self.outer_rects(
                    0,
                    &self.app.frisket,
                    self.app.maximized,
                    (self.width.max(1), self.height.max(1)),
                )
            });
        primary_content_plan_with_rects(
            &self.app,
            &self.content_sessions,
            self.width,
            self.height,
            frame.as_deref(),
            &self.outer_float_rects(0),
        )
    }

    pub(super) fn pane_content(&self, id: crate::panes::PaneId) -> Option<PaneContent> {
        self.app.pane_content(id).cloned()
    }

    pub(super) fn pane_click_actions(
        &mut self,
        pane_id: crate::panes::PaneId,
        content: &PaneContent,
        local: (f32, f32),
        dims: (u32, u32),
    ) -> Vec<Action> {
        self.pane_input_actions(pane_id, content, local, dims, None)
    }

    pub(super) fn pane_input_actions(
        &mut self,
        pane_id: crate::panes::PaneId,
        content: &PaneContent,
        local: (f32, f32),
        dims: (u32, u32),
        key: Option<cambium::KeyEvent>,
    ) -> Vec<Action> {
        let (lx, ly) = local;
        let (rw, rh) = dims;
        let mut out = Vec::new();
        macro_rules! input {
            ($pane:expr) => {
                match key.clone() {
                    Some(event) => $pane.key_inline(event),
                    None => $pane.click(lx, ly, rw, rh),
                }
            };
        }
        match content {
            PaneContent::Trail | PaneContent::Comms => {
                if let Some(pane) = self.renderers.trail.get_mut(&pane_id) {
                    for action in input!(pane) {
                        match action {
                            crate::trail_pane::TrailPaneAction::Edited => {},
                            crate::trail_pane::TrailPaneAction::Place(action) => out.push(*action),
                            crate::trail_pane::TrailPaneAction::Navigate(url) => {
                                out.push(Action::OpenAddress(url))
                            },
                            crate::trail_pane::TrailPaneAction::Recover(id) => {
                                match id.parse::<uuid::Uuid>() {
                                    Ok(id) => out.push(Action::RecoverDeletedNode(id)),
                                    Err(_) => {
                                        self.app.note(crate::observe::AppEvent::InteractionMissed {
                                            what: "recover",
                                            target: id.clone(),
                                        })
                                    },
                                }
                            },
                            crate::trail_pane::TrailPaneAction::RecoverSession(id) => {
                                if let Ok(id) = id.parse::<uuid::Uuid>() {
                                    out.push(Action::RecoverSession(
                                        crate::panes::SessionId::from_uuid(id),
                                    ));
                                }
                            },
                        }
                    }
                }
            },
            PaneContent::Roster => {
                if let Some(grid) = self.renderers.roster.get_mut(&pane_id) {
                    let actions = input!(grid);
                    self.app.roster_tab = grid.selected_tab().0;
                    for action in actions {
                        match action {
                            crate::cambium_pane::RosterAction::Binding(intent) => {
                                out.push(Action::SetPaneBinding(intent));
                            },
                            crate::cambium_pane::RosterAction::Part(id) => {
                                self.app.graph_views.parts.choose(id);
                                self.request_redraw()
                            },
                            crate::cambium_pane::RosterAction::Navigate(url) => {
                                out.push(Action::OpenAddress(url))
                            },
                        }
                    }
                }
            },
            content
                if content.uses_gloss_renderer() || matches!(content, PaneContent::Overmap(_)) =>
            {
                let panes = if content.uses_gloss_renderer() {
                    &mut self.renderers.gloss
                } else {
                    &mut self.renderers.overmap
                };
                if let Some(pane) = panes.get_mut(&pane_id) {
                    for intent in input!(pane) {
                        match intent {
                            crate::swatch_pane::SwatchIntent::Activate(
                                crate::swatch_pane::SwatchActivate::Open(url),
                            ) => out.push(Action::OpenAddress(url)),
                            crate::swatch_pane::SwatchIntent::Activate(
                                crate::swatch_pane::SwatchActivate::Switch(id),
                            ) => out.push(Action::SelectScopeMere(id)),
                            crate::swatch_pane::SwatchIntent::Activate(
                                crate::swatch_pane::SwatchActivate::Recover(id),
                            ) => out.push(Action::RecoverDeletedNode(id)),
                            crate::swatch_pane::SwatchIntent::Validation(intent) => {
                                out.push(intent.into_action(pane_id));
                            },
                            crate::swatch_pane::SwatchIntent::Expand => {
                                self.app.focus = crate::surface::FocusTarget::Graph(
                                    self.app.default_graph_pane(),
                                );
                            },
                        }
                    }
                }
            },
            PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::ARRANGE => {
                if let Some(pane) = self.renderers.arrange.get_mut(&pane_id) {
                    for intent in input!(pane) {
                        if let Some(action) = intent.into_action() {
                            out.push(action);
                        }
                    }
                }
            },
            PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::TRANSCRIPT => {
                if let Some(pane) = self.renderers.transcript.get_mut(&pane_id) {
                    for action in input!(pane) {
                        let crate::transcript_pane::TranscriptPaneAction::Repeat(entry) = action;
                        out.push(Action::RepeatShellEntry(entry));
                    }
                }
            },
            PaneContent::Workbench => {
                if let Some(pane) = self.renderers.workbench.get_mut(&pane_id) {
                    out.extend(
                        input!(pane)
                            .into_iter()
                            .map(|event| Action::WorkbenchActivate(event.0)),
                    );
                    out.extend(pane.take_read_actions());
                }
            },
            PaneContent::Registered(kind) if crate::controls::places::editor(kind.as_str()) => {
                if let Some(pane) = self.renderers.settings.get_mut(&pane_id) {
                    input!(pane);
                }
            },
            PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::PUBLISHING => {
                if let Some(pane) = self.renderers.publish.get_mut(&pane_id) {
                    input!(pane);
                }
            },
            PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::SHARED_KNOT => {
                if let Some(pane) = self.renderers.shared_knot.get_mut(&pane_id) {
                    input!(pane);
                }
            },
            PaneContent::Registered(kind)
                if kind.as_str() == crate::panes::kind::DEVICE_RECEIPTS =>
            {
                if let Some(pane) = self.renderers.device_receipts.get_mut(&pane_id) {
                    input!(pane);
                }
            },
            PaneContent::Registered(kind)
                if kind.as_str() == crate::panes::kind::FROZEN_PROJECTION =>
            {
                if let Some(pane) = self.renderers.frozen_projection.get_mut(&pane_id) {
                    input!(pane);
                }
            },
            PaneContent::Inspector => {
                let intents = self
                    .renderers
                    .inspector
                    .get_mut(&pane_id)
                    .map(|pane| input!(pane))
                    .unwrap_or_default();
                for intent in intents {
                    match intent {
                        crate::inspector_pane::InspectorIntent::RecordAction {
                            source,
                            admission,
                            submission,
                        } => self
                            .submit_inspector_record_action(pane_id, source, admission, submission),
                        crate::inspector_pane::InspectorIntent::ClipToKnot { offer } => {
                            self.clip_document_to_knot(offer)
                        },
                        crate::inspector_pane::InspectorIntent::Binding(intent) => {
                            out.push(Action::SetPaneBinding(intent))
                        },
                        crate::inspector_pane::InspectorIntent::NewResearchNote => {
                            out.push(Action::NewResearchNote)
                        },
                        crate::inspector_pane::InspectorIntent::OpenResearchNote => {
                            out.push(Action::OpenResearchNote)
                        },
                        crate::inspector_pane::InspectorIntent::ChooseResearchNote { choice } => {
                            out.push(Action::ChooseResearchNote { choice })
                        },
                        crate::inspector_pane::InspectorIntent::CaptureSourceDocument {
                            target,
                        } => out.push(Action::CaptureSourceDocument { target }),
                        crate::inspector_pane::InspectorIntent::InspectIdentity {
                            source,
                            keep_documents,
                        } => out.push(Action::InspectKeptIdentity {
                            pane: pane_id,
                            source,
                            keep_documents,
                        }),
                        crate::inspector_pane::InspectorIntent::PeekLinkedPage(target) => {
                            out.push(Action::FocusCard(crate::focus_card::Command::Peek(target)))
                        },
                        crate::inspector_pane::InspectorIntent::ShowConnection(command) => {
                            out.push(Action::ShowConnection(command))
                        },
                        crate::inspector_pane::InspectorIntent::SetViewer { member, viewer } => {
                            out.push(Action::SetViewerOverride { member, viewer })
                        },
                    }
                }
            },
            _ => {},
        }
        out
    }

    pub(super) fn deliver_inline_event(
        &mut self,
        pane: crate::panes::PaneId,
        event: cambium::KeyEvent,
    ) -> bool {
        if self.renderers.inline_mount(pane).is_none()
            || !self.focus_in_window(self.input_window, self.app.focus)
        {
            return false;
        }
        let plan = if self.input_window == 0 {
            self.surface_plan()
        } else {
            let Some(lens) = self
                .lens_windows
                .values()
                .find(|lens| lens.ordinal as u64 + 1 == self.input_window)
            else {
                return false;
            };
            self.lens_plan(lens.ordinal, lens.width, lens.height)
        };
        let Some(surface) = plan
            .iter()
            .find(|s| s.kind == crate::surface::SurfaceKind::Pane(pane))
        else {
            return false;
        };
        let Some(content) = self.pane_content(pane) else {
            return false;
        };
        self.app.active_pane = Some(pane);
        let dims = (
            surface.rect.w.round().max(1.0) as u32,
            surface.rect.h.round().max(1.0) as u32,
        );
        let focus = self.renderers.inline_focus(pane);
        for action in self.pane_input_actions(pane, &content, (0.0, 0.0), dims, Some(event)) {
            self.act(action);
        }
        if self.renderers.inline_focus(pane) != focus {
            self.renderers.reveal_inline_focus(pane);
        }
        self.focus_from_keys = true;
        if let Some(frame) = self
            .outer_frames
            .borrow_mut()
            .get_mut(&(self.input_window as usize))
        {
            frame.body_focus = self.renderers.inline_focus(pane);
            frame.controls.observe_body_mutations();
        }
        self.request_redraw();
        true
    }

    pub(super) fn projected_a11y_tree(&mut self) -> document_a11y::Projected {
        let plan = self.surface_plan();
        self.projected_a11y_tree_in(&plan, None)
    }

    pub(super) fn projected_a11y_tree_in(
        &mut self,
        plan: &[crate::surface::Surface],
        mut observations: Option<&mut crate::a11y::Observations>,
    ) -> document_a11y::Projected {
        let pane_rects = plan
            .iter()
            .filter_map(|surface| match surface.kind {
                crate::surface::SurfaceKind::Pane(pane) => Some((pane, surface.rect)),
                _ => None,
            })
            .collect();
        let focused_pane = match self.app.focus {
            crate::surface::FocusTarget::Pane(pane) => Some(pane),
            _ => None,
        };
        let contributed = crate::contributed_a11y::project(
            &self.renderers.contributed,
            &pane_rects,
            focused_pane,
            observations.as_deref_mut(),
        );
        let contributed_focus = contributed.focus;
        let mut trees = contributed.trees;
        for (&pane, &rect) in &pane_rects {
            if matches!(self.pane_content(pane), Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::ARRANGE)
                && let Some(tree) = crate::arrange_pane::physics_refusal_tree(&self.app, pane, rect)
            {
                trees.insert(pane, tree);
            }
            if matches!(self.pane_content(pane), Some(PaneContent::Gloss(config))
                if config.sections.iter().any(|id| id == "diagnostics"))
                && let Some(tree) = self
                    .renderers
                    .gloss
                    .get(&pane)
                    .and_then(|surface| surface.diagnostic_tree(pane, rect))
            {
                trees.insert(pane, tree);
            }
        }
        let (tree, routes) =
            crate::a11y::project_app_with_routes_and_contributions(&self.app, trees);
        let focus = contributed_focus.filter(|focus| tree.nodes.iter().any(|(id, _)| id == focus));
        let mut frame = document_a11y::Projected {
            tree,
            routes,
            focus,
            guests: contributed.guests,
            admissions: contributed
                .routes
                .into_iter()
                .map(|(id, route)| (id, a11y_bridge::Admission::Contributed(route)))
                .collect(),
        };
        let header_focus = if self
            .app
            .blueprint_space(crate::action::SpaceRef::Primary)
            .is_none()
        {
            let focused = frame_keys::header_focus_in_window(
                self.outer_focus.as_ref(),
                0,
                self.app.session_id.as_uuid(),
            );
            self.outer_frames
                .borrow()
                .get(&0)
                .and_then(|outer| outer.accessibility(focused))
                .and_then(|outer| {
                    let parent = uxtree::node_id_for_path(&format!(
                        "frisket/{}",
                        self.app.frisket.id.as_str()
                    ));
                    let bodies = crate::panes::pane_projection_ids(&self.app.frisket);
                    crate::frame_a11y::graft(&mut frame.tree, parent, &bodies, outer)
                })
                .and_then(|(routes, focus)| {
                    frame.routes.extend(routes.into_iter().map(|(id, route)| {
                        let envelope = crate::a11y::action_envelope(
                            frame.tree.root,
                            id,
                            crate::a11y::A11yRoute::Frame(route),
                        );
                        (id, envelope)
                    }));
                    focus
                })
        } else {
            None
        };
        self.project_document_accessibility(&mut frame, plan, observations);
        frame.focus = frame_keys::accessibility_focus(
            crate::a11y::host_input_focus(&self.app),
            header_focus,
            frame.focus,
        );
        let published: std::collections::HashSet<_> =
            frame.tree.nodes.iter().map(|(id, _)| *id).collect();
        frame.focus = frame.focus.filter(|id| published.contains(id));
        frame.routes.retain(|id, _| published.contains(id));
        let mounted: std::collections::HashSet<_> = frame
            .tree
            .nodes
            .iter()
            .filter_map(|(_, n)| n.tree_id())
            .collect();
        frame
            .guests
            .retain(|guest| mounted.contains(&guest.tree_id));
        frame
            .admissions
            .retain(|(tree, _), _| mounted.contains(tree));
        frame
    }

    fn a11y_tree_is_read(&self) -> bool {
        let scripted = self.shared_scenario.is_some()
            && (self.content_sessions.surface_count() > 0
                || self.content_sessions.pool.iter().next().is_some());
        scripted
            || self
                .a11y_adapter
                .iter()
                .chain(self.lens_windows.values().map(|lens| &lens.a11y))
                .any(|publisher| publisher.activation_epoch() > 0)
            || std::env::var_os("TURNSTONE_PROFILE_EAGER_A11Y").is_some()
    }

    pub(super) fn refresh_a11y_tree(&mut self) {
        if self.a11y_tree_is_read() {
            self.push_a11y_tree();
        } else {
            self.sync_content_placements();
            self.drain_surface_accessibility();
            tracing::debug!(target: "turnstone::shell::render", "native a11y unread");
        }
    }

    pub(super) fn push_a11y_tree(&mut self) {
        self.sync_content_placements();
        self.drain_surface_accessibility();
        let plan = self.surface_plan();
        let current = self.window_foreign_a11y_placements_with(0, plan.clone());
        if self
            .a11y_surface_layout
            .iter()
            .any(|(node, _)| !current.iter().any(|(n, _)| n == node))
        {
            let retained = current
                .into_iter()
                .filter(|(node, _)| self.a11y_surface_layout.iter().any(|(n, _)| n == node))
                .collect();
            self.push_primary_a11y_tree(Some(retained), &plan);
        }
        self.withdraw_lens_a11y_departures();
        self.push_primary_a11y_tree(None, &plan);
        self.push_lens_a11y_trees();
    }
}
