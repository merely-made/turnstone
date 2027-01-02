use super::*;

impl Shell {
    fn withdraw_consumed_deferral(
        &mut self,
        node: uuid::Uuid,
        request: crate::web_policy::PendingRequest,
    ) {
        if self
            .app
            .content
            .facts(node)
            .is_some_and(|facts| facts.engine == inker::routing::ENGINE_SCRYING_WEB)
        {
            self.web_policy.withdraw_one(&request, "answer-failed");
            self.project_policy_summary(node);
        }
    }

    pub fn answer_permission_request(
        &mut self,
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        answer: inker::PermissionAnswer,
        retention: crate::web_policy::PermissionRetention,
    ) -> Result<(), String> {
        if self.web_policy.permission_request(node, id).is_none() {
            return Err("permission request is no longer pending".into());
        }
        if let Err(error) = self.answer_surface_permission(node, id, answer) {
            self.withdraw_consumed_deferral(
                node,
                crate::web_policy::PendingRequest::Permission { node, id },
            );
            return Err(error);
        }
        let result = self
            .web_policy
            .complete_permission(node, id, answer, retention)
            .map_err(|error| error.to_string());
        self.project_policy_summary(node);
        result
    }

    pub fn answer_authentication_request(
        &mut self,
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        answer: inker::HttpAuthenticationAnswer,
        remember_for_process: bool,
    ) -> Result<(), String> {
        if self.web_policy.authentication_challenge(node, id).is_none() {
            return Err("authentication request is no longer pending".into());
        }
        if let Err(error) = self.answer_surface_authentication(node, id, &answer) {
            self.withdraw_consumed_deferral(
                node,
                crate::web_policy::PendingRequest::Authentication { node, id },
            );
            return Err(error);
        }
        self.web_policy
            .complete_authentication(node, id, &answer, remember_for_process)
            .map_err(|error| error.to_string())?;
        self.project_policy_summary(node);
        Ok(())
    }

    pub(super) fn expire_user_agent_requests(&mut self) {
        for expired in self.web_policy.expire(std::time::Instant::now()) {
            match expired {
                crate::web_policy::PendingRequest::Permission { node, id } => {
                    if let Err(error) =
                        self.answer_surface_permission(node, id, inker::PermissionAnswer::Dismiss)
                    {
                        tracing::warn!(%node, request_id = id.get(), %error, "timed-out permission request could not be dismissed");
                    }
                    self.project_policy_summary(node);
                    let effects =
                        self.app
                            .apply_update(crate::action::Update::UserAgentRequestWithdrawn {
                                request: crate::user_agent_decision::UserAgentRequestKey::new(
                                    node, id,
                                ),
                                kind: "permission",
                                reason: "timed-out",
                            });
                    self.run_effects(effects);
                },
                crate::web_policy::PendingRequest::Authentication { node, id } => {
                    if let Err(error) = self.answer_surface_authentication(
                        node,
                        id,
                        &inker::HttpAuthenticationAnswer::Cancel,
                    ) {
                        tracing::warn!(%node, request_id = id.get(), %error, "timed-out authentication request could not be cancelled");
                    }
                    self.project_policy_summary(node);
                    let effects =
                        self.app
                            .apply_update(crate::action::Update::UserAgentRequestWithdrawn {
                                request: crate::user_agent_decision::UserAgentRequestKey::new(
                                    node, id,
                                ),
                                kind: "authentication",
                                reason: "timed-out",
                            });
                    self.run_effects(effects);
                },
            }
        }
        self.sync_ime_allowed();
    }

    pub(in super::super) fn withdraw_user_agent_requests(
        &mut self,
        node: uuid::Uuid,
        reason: &'static str,
    ) {
        let withdrawn = self.web_policy.withdraw_node(node, reason);
        for request in withdrawn {
            let (id, kind) = match request {
                crate::web_policy::PendingRequest::Permission { id, .. } => {
                    if let Err(error) =
                        self.answer_surface_permission(node, id, inker::PermissionAnswer::Dismiss)
                    {
                        tracing::debug!(%node, request_id = id.get(), %error, "withdrawn permission callback was already unavailable");
                    }
                    (id, "permission")
                },
                crate::web_policy::PendingRequest::Authentication { id, .. } => {
                    if let Err(error) = self.answer_surface_authentication(
                        node,
                        id,
                        &inker::HttpAuthenticationAnswer::Cancel,
                    ) {
                        tracing::debug!(%node, request_id = id.get(), %error, "withdrawn authentication callback was already unavailable");
                    }
                    (id, "authentication")
                },
            };
            let effects = self
                .app
                .apply_update(crate::action::Update::UserAgentRequestWithdrawn {
                    request: crate::user_agent_decision::UserAgentRequestKey::new(node, id),
                    kind,
                    reason,
                });
            self.run_effects(effects);
        }
        if !self.web_policy.summary(node).permissions.is_empty()
            || !self.web_policy.summary(node).authentication.is_empty()
        {
            self.project_policy_summary(node);
        }
        self.sync_ime_allowed();
    }

    pub(in super::super) fn withdraw_all_user_agent_requests(&mut self, reason: &'static str) {
        let nodes = self.web_policy.pending_nodes();
        for node in nodes {
            self.withdraw_user_agent_requests(node, reason);
        }
    }

    pub(super) fn answer_surface_permission(
        &mut self,
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        answer: inker::PermissionAnswer,
    ) -> Result<(), String> {
        let producer = self
            .content_sessions
            .surface_mut(&node)
            .ok_or_else(|| "requesting surface no longer exists".to_string())?;
        let web = producer
            .as_web_surface()
            .ok_or_else(|| "requesting surface has no web control plane".to_string())?;
        web.answer_permission(id, answer)
            .map_err(|error| error.to_string())
    }

    pub(super) fn answer_surface_authentication(
        &mut self,
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        answer: &inker::HttpAuthenticationAnswer,
    ) -> Result<(), String> {
        let producer = self
            .content_sessions
            .surface_mut(&node)
            .ok_or_else(|| "requesting surface no longer exists".to_string())?;
        let web = producer
            .as_web_surface()
            .ok_or_else(|| "requesting surface has no web control plane".to_string())?;
        web.answer_http_authentication(id, answer)
            .map_err(|error| error.to_string())
    }

    pub(super) fn project_policy_summary(&mut self, node: uuid::Uuid) {
        let value = self.web_policy.facet_value(node);
        if let Err(error) = self.app.graph_runtimes.edit_facets(|facets| {
            facets.set(
                node,
                periplus::FacetId::new(crate::web_policy::USER_AGENT_POLICY_FACET),
                value,
                &periplus::AcceptAll,
            )
        }) {
            tracing::warn!(%node, %error, "could not project user-agent policy summary facet");
        }
    }

    pub(in super::super) fn pane_scene_by_kind(
        &mut self,
        pane_id: crate::panes::PaneId,
        content: Option<&PaneContent>,
        rw: u32,
        rh: u32,
        inline: Option<&crate::ui::InlineLayoutHandle>,
    ) -> Scene {
        let scale = self.app.pane_layout_scale(pane_id);
        let (pw, ph) = (rw as f32 / scale, rh as f32 / scale);
        let (lw, lh) = ((pw.round() as u32).max(1), (ph.round() as u32).max(1));
        if let Some(spec) = self.contributed_pane_spec(pane_id, content) {
            if spec.kind.as_str() == super::super::structured_source::PANE_KIND {
                self.reconcile_structured_source();
            }
            if crate::mod_viewer::mod_of_kind(spec.kind.as_str()).is_some() {
                self.mod_viewer
                    .publish(self.app.graph_runtimes.graph(), self.app.sheet_theme());
            }
            return match self
                .renderers
                .contributed
                .resolve(&spec, &self.surface_providers)
            {
                Ok(pane) => {
                    let scene = pane.scene(rw, rh, scale);
                    let record = pane.session().published_record();
                    let actions = pane.session().published_actions();
                    if self.app.publish_surface_record(pane_id, record) {
                        self.request_redraw();
                    }
                    if self.app.publish_surface_actions(pane_id, actions) {
                        self.request_redraw();
                    }
                    scene
                },
                Err(error) => {
                    crate::ui::pane_scene(&format!("Surface admission failed: {error}"), lw, lh)
                },
            };
        }
        let dom = self.renderers.dom.clone();
        let mount = || Some(cambium::RetainedMount::new(dom.clone()));
        macro_rules! open {
            ($pane:expr) => {{
                let mut pane = $pane;
                if let Some(layout) = inline {
                    pane.bind_inline(layout);
                }
                pane
            }};
        }
        match content {
            Some(PaneContent::Trail | PaneContent::Comms) => {
                let pane = self
                    .renderers
                    .trail
                    .entry(pane_id)
                    .or_insert_with(|| open!(crate::trail_pane::TrailPane::new_in(mount())));
                if matches!(content, Some(PaneContent::Comms)) {
                    pane.sync_places(&self.app, pane_id);
                } else {
                    pane.sync(&self.app);
                }
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Roster) => {
                let owns_focus = self.app.focus == crate::surface::FocusTarget::Pane(pane_id)
                    && self.outer_focus.is_none()
                    && !self.app.omnibar.open
                    && !self.app.document_find.open
                    && !self.app.user_agent_decision.is_open();
                let grid = self
                    .renderers
                    .roster
                    .entry(pane_id)
                    .or_insert_with(|| open!(crate::cambium_pane::RosterGrid::new_in(mount())));
                grid.sync(&self.app, pane_id, pw, ph);
                grid.show_focus(owns_focus);
                grid.scene(rw, rh, scale)
            },
            Some(PaneContent::Gloss(cfg)) => {
                let providers = crate::sections::resolve(&cfg.sections);
                let pane = self.renderers.gloss.entry(pane_id).or_insert_with(|| {
                    open!(crate::swatch_pane::SwatchPane::new_in(
                        mount(),
                        crate::swatch_pane::GLOSS_MINIMAP,
                    ))
                });
                pane.set_sections(providers);
                pane.sync(&self.app, pw, ph);
                let mut wants_frame = pane.wants_frame();
                let mut scene = pane.scene(rw, rh, scale);
                let section = self.app.section_reveal(pane_id);
                match section.and_then(|section| pane.reveal_section(section)) {
                    Some(true) => {
                        self.app.clear_section_reveal();
                        scene = pane.scene(rw, rh, scale);
                    },
                    Some(false) => wants_frame = true,
                    None => {},
                }
                if wants_frame {
                    self.request_redraw();
                }
                scene
            },
            Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::RESOURCE_NEIGHBORHOOD =>
            {
                let pane = self.renderers.gloss.entry(pane_id).or_insert_with(|| {
                    open!(crate::swatch_pane::SwatchPane::new_in(
                        mount(),
                        crate::swatch_pane::RESOURCE_NEIGHBORHOOD,
                    ))
                });
                let reads = pane.sync_neighborhood(
                    &self.app,
                    pane_id,
                    self.neighborhood_passages.get(&pane_id),
                    pw,
                    ph,
                );
                for read in reads {
                    let failure = read.unavailable();
                    if !self.trail_handle.command(
                        crate::trail_memory::TrailCommand::ReopenNeighborhood(Box::new(read)),
                    ) {
                        pane.accept_neighborhood_read(failure);
                        if let Some(window) = &self.window {
                            window.request_redraw();
                        }
                    }
                }
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Inspector) => {
                let admission = self
                    .renderers
                    .inspector
                    .entry(pane_id)
                    .or_insert_with(|| open!(crate::inspector_pane::InspectorPane::new_in(mount())))
                    .admission();
                let (clip_target, clip_offer, clip_status) =
                    self.research_clip_offer(pane_id, admission);
                let pane = self.renderers.inspector.get_mut(&pane_id).unwrap();
                pane.sync(
                    &self.app,
                    pane_id,
                    clip_target.as_deref(),
                    clip_offer,
                    &clip_status,
                );
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Workbench) => {
                let pane = self.renderers.workbench.entry(pane_id).or_insert_with(|| {
                    open!(crate::workbench_pane::WorkbenchPane::new_in(mount()))
                });
                pane.sync(&self.app, pane_id, rw as f32, rh as f32);
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::TRANSCRIPT =>
            {
                let pane = self.renderers.transcript.entry(pane_id).or_insert_with(|| {
                    open!(crate::transcript_pane::TranscriptPane::new_in(mount()))
                });
                pane.sync(self.app.shell_transcript());
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Registered(kind)) if kind.as_str() == crate::panes::kind::ARRANGE => {
                let pane =
                    self.renderers.arrange.entry(pane_id).or_insert_with(|| {
                        open!(crate::arrange_pane::ArrangePane::new_in(mount()))
                    });
                pane.sync_for_pane(&self.app, pane_id);
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Registered(kind))
                if crate::controls::places::editor(kind.as_str()) =>
            {
                let live_settings = self.live_settings.clone();
                let pane = self.renderers.settings.entry(pane_id).or_insert_with(|| {
                    open!(crate::settings_pane::SettingsPane::new_in(
                        mount(),
                        self.app.data_root.clone(),
                        Some(live_settings),
                    ))
                });
                pane.sync_for_pane(&self.app, pane_id);
                let mut scene = pane.scene(rw, rh, scale);
                let section = self.app.section_reveal(pane_id);
                match section.and_then(|section| pane.reveal_section(section)) {
                    Some(true) => {
                        self.app.clear_section_reveal();
                        scene = pane.scene(rw, rh, scale);
                    },
                    Some(false) => self.request_redraw(),
                    None => {},
                }
                scene
            },
            Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::PUBLISHING =>
            {
                let service = self.publish_service.clone();
                let pane = self.renderers.publish.entry(pane_id).or_insert_with(|| {
                    open!(crate::publish_pane::PublishPane::new_in(mount(), service))
                });
                pane.sync();
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::SHARED_KNOT =>
            {
                let service = self.shared_knot_service.clone();
                let pane = self
                    .renderers
                    .shared_knot
                    .entry(pane_id)
                    .or_insert_with(|| {
                        open!(crate::share_reader_pane::SharedKnotPane::new_in(
                            mount(),
                            service
                        ))
                    });
                pane.sync();
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::DEVICE_RECEIPTS =>
            {
                let service = self.device_receipts_service.clone();
                let pane = self
                    .renderers
                    .device_receipts
                    .entry(pane_id)
                    .or_insert_with(|| {
                        open!(crate::device_receipts_pane::DeviceReceiptsPane::new_in(
                            mount(),
                            service,
                        ))
                    });
                pane.sync();
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Registered(kind))
                if kind.as_str() == crate::panes::kind::FROZEN_PROJECTION =>
            {
                let pane = self
                    .renderers
                    .frozen_projection
                    .entry(pane_id)
                    .or_insert_with(|| {
                        open!(crate::frozen_projection_pane::FrozenProjectionPane::new_in(
                            mount()
                        ))
                    });
                pane.sync(&self.app);
                pane.scene(rw, rh, scale)
            },
            Some(PaneContent::Overmap(cfg)) => {
                let providers = crate::sections::resolve(&cfg.sections);
                let pane = self.renderers.overmap.entry(pane_id).or_insert_with(|| {
                    open!(crate::swatch_pane::SwatchPane::new_in(
                        mount(),
                        crate::swatch_pane::OVERMAP_LINEAGE,
                    ))
                });
                pane.set_sections(providers);
                pane.sync(&self.app, pw, ph);
                pane.scene(rw, rh, scale)
            },
            other => {
                let label = other
                    .map(|c| match &c {
                        PaneContent::Registered(kind) => {
                            crate::unavailable_pane::contributed_label(kind)
                                .unwrap_or_else(|| pane_display_label(c))
                        },
                        _ => pane_display_label(c),
                    })
                    .unwrap_or_default();
                let pane = self
                    .renderers
                    .placeholder
                    .entry(pane_id)
                    .or_insert_with(|| open!(crate::inline_pane::InlinePane::new(dom.clone())));
                pane.sync(label);
                pane.scene(rw, rh, scale)
            },
        }
    }

    pub(in super::super) fn contributed_pane_spec(
        &self,
        pane_id: crate::panes::PaneId,
        content: Option<&PaneContent>,
    ) -> Option<crate::panes::PaneSpec> {
        let PaneContent::Registered(kind) = content? else {
            return None;
        };
        let spec = self
            .app
            .space(self.app.space_of(pane_id)?)?
            .outer_workspace()
            .ok()
            .and_then(|frame| frame.descriptors.get(&pane_id.0).cloned())
            .and_then(|value| serde_json::from_value::<crate::panes::PaneSpec>(value).ok())
            .or_else(|| {
                self.app
                    .blueprint_space(self.app.space_of(pane_id)?)?
                    .pane(pane_id)
                    .cloned()
            })?;
        (&spec.kind == kind && self.surface_providers.contains_pane_kind(&spec.kind))
            .then(|| spec.clone())
    }
}
