// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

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
    /// Submit a control that Arrange offers from the graph pane it
    /// follows. Refused, with a reason Arrange shows, when what it follows or
    /// the controls it saw have changed (plan D46).
    pub(super) fn submit_followed_control(
        &mut self,
        pane: crate::panes::PaneId,
        source: crate::panes::PaneId,
        admission: uuid::Uuid,
        submission: cambium::SurfaceControlSubmission,
    ) {
        let current = self.app.followed_controls(pane).is_some_and(
            |(current_source, current_admission, controls)| {
                current_source == source
                    && current_admission == admission
                    && controls.revision == submission.revision
            },
        );
        let result = if current {
            self.renderers
                .contributed
                .get_mut(source)
                .ok_or_else(|| "The graph pane closed.".to_string())
                .and_then(|pane| pane.session_mut().submit_control(submission))
        } else {
            Err(cambium::STALE_CONTROLS.into())
        };
        if let Some(pane) = self.renderers.arrange.get_mut(&pane) {
            pane.control_status(match result {
                Ok(()) => "Asked the graph pane to change.".into(),
                Err(reason) => reason,
            });
        }
        self.request_redraw();
    }

    pub(super) fn refresh_followed_surface_actions(&mut self) {
        let inspectors: Vec<_> = self
            .renderers
            .inspector
            .keys()
            .chain(self.renderers.arrange.keys())
            .copied()
            .collect();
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
                    pane.session().published_controls(),
                    pane.session().published_search(),
                    redraw,
                )
            });
            if let Some((record, actions, controls, search, redraw)) = refreshed {
                changed |= self.app.publish_surface_record(source, record);
                changed |= self.app.publish_surface_actions(source, actions);
                changed |= self.app.publish_surface_controls(source, controls);
                changed |= self.app.publish_surface_search(source, search);
                changed |= redraw;
            }
        }
        if changed {
            self.request_redraw();
        }
    }

    /// The current surface plan, from app truth plus the window size. The one
    /// place render and input agree on which surfaces exist and where, so a
    /// pointer always hits exactly what the last frame drew. The base layer is
    /// the frisket pane tree (rung 5 slice C): the Orrery leaf is the canvas,
    /// every other leaf a pane. Content insets over the canvas; chrome sits on
    /// top.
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

    /// A pane's `PaneContent`, looked up from the frisket tree by id.
    pub(super) fn pane_content(&self, id: crate::panes::PaneId) -> Option<PaneContent> {
        self.app.pane_content(id).cloned()
    }

    /// A pane's display label, looked up from the frisket tree by id.
    pub(super) fn pane_label(&self, id: crate::panes::PaneId) -> String {
        self.pane_content(id)
            .map(|content| pane_display_label(&content))
            .unwrap_or_default()
    }

    /// Click the list-pane (Roster) row whose text contains `substr`
    /// (scenario `click-row`). The shell owns the pane rects and rows, so it
    /// resolves the row's window position and delivers a real click through the
    /// shared pointer path — a receipt names a row by text, not pixels.

    /// A pane click's resulting Actions, by kind — the cambium round trip
    /// (hit-test the runner's DOM, dispatch, convert what bubbles) packaged
    /// for any window. Lens windows drive this; the primary press arm carries
    /// its own copy of these round trips today (collapsing it here is a
    /// follow-on simplification). Side-mirrors happen here (roster_tab, the
    /// gloss Expand focus); durable
    /// intents come back as Actions for the caller to lower.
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
            PaneContent::Roster => {
                if let Some(grid) = self.renderers.roster.get_mut(&pane_id) {
                    let actions = input!(grid);
                    self.app.roster_tab = grid.selected_tab().0;
                    for action in actions {
                        match action {
                            crate::cambium_pane::RosterAction::Binding(intent) => {
                                out.push(Action::SetPaneBinding(intent));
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
                            // A composed Removed row: recover by ORIGINAL id.
                            crate::swatch_pane::SwatchIntent::Activate(
                                crate::swatch_pane::SwatchActivate::Recover(id),
                            ) => out.push(Action::RecoverDeletedNode(id)),
                            // A composed Removed row for a closed session.
                            crate::swatch_pane::SwatchIntent::Activate(
                                crate::swatch_pane::SwatchActivate::RecoverSession(id),
                            ) => out.push(Action::RecoverSession(id)),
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
                let intents = self
                    .renderers
                    .arrange
                    .get_mut(&pane_id)
                    .map(|pane| input!(pane))
                    .unwrap_or_default();
                for intent in intents {
                    match intent {
                        crate::arrange_pane::ArrangeIntent::Control {
                            source,
                            admission,
                            submission,
                        } => self.submit_followed_control(pane_id, source, admission, submission),
                        intent => out.extend(intent.into_action()),
                    }
                }
            },
            PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::PLACES => {
                if let Some(pane) = self.renderers.places.get_mut(&pane_id) {
                    out.extend(input!(pane).into_iter().map(crate::places_pane::PlacesIntent::into_action));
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
            PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::SETTINGS => {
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
                        crate::inspector_pane::InspectorIntent::SetViewer { member, viewer } => {
                            out.push(Action::SetViewerOverride { member, viewer })
                        },
                        crate::inspector_pane::InspectorIntent::CopyCitation { text } => {
                            out.push(Action::CopyText(text))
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
        for action in self.pane_input_actions(pane, &content, (0.0, 0.0), dims, Some(event)) {
            self.act(action);
        }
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
        self.projected_a11y_tree_in(&plan)
    }

    pub(super) fn projected_a11y_tree_in(
        &mut self,
        plan: &[crate::surface::Surface],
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
        self.project_document_accessibility(&mut frame, plan);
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

    /// Publish each retained change on its event frame, including the frame
    /// that settles into idle. Observation uses this same composed forest.
    pub(super) fn push_a11y_tree(&mut self) {
        self.sync_content_placements();
        self.drain_surface_accessibility();
        // One plan serves the whole publication; nothing below changes it.
        let plan = self.surface_plan();
        // All losing native parents detach before any destination attaches.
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
