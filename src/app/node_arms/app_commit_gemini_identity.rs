use super::*;

#[derive(Clone, Copy)]
enum Landing {
    Visit,
    Link { source: Uuid, new_surface: bool },
    Replace { member: Uuid },
}

fn leave_page(
    canvas: &mut cartography::canvas::Canvas,
    member: Uuid,
    step: impl FnOnce(&mut cartography::canvas::Canvas) -> Option<String>,
) -> Option<String> {
    let page = |url: &str| url.split('#').next().map(str::to_owned);
    let left = canvas
        .graph()
        .get_node_by_id(member)
        .and_then(|(_, node)| page(node.url()));
    let url = step(canvas)?;
    if page(&url) != left {
        canvas.set_node_title_for(member, url.clone());
    }
    Some(url)
}

impl App {
    pub(super) fn commit_gemini_identity(
        &mut self,
        input: crate::ui::GeminiIdentityPrompt,
    ) -> Vec<Effect> {
        let current = self
            .graph_runtimes
            .graph_containing_member(input.node)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| {
                crate::browse::still_current(canvas, input.node, &input.requested_url)
            });
        if !current || !self.omnibar.open || input.persona != self.gemini_persona() {
            self.omnibar = OmnibarState::default();
            self.shell.close_omnibar();
            self.focus = FocusTarget::Graph(self.default_graph_pane());
            return vec![Effect::Redraw];
        }

        let bound = match &self.identity {
            Some(root) => self
                .gemini_identities
                .bind(root.as_ref(), &input.identity_url),
            None => Err(crate::denizen::PENDING_IDENTITY.to_string()),
        };
        let origin = match bound {
            Ok(origin) => origin,
            Err(error) => {
                self.omnibar = OmnibarState::default();
                self.shell.close_omnibar();
                self.focus = FocusTarget::Graph(self.default_graph_pane());
                if matches!(
                    self.content.get(input.node),
                    Some(crate::content::NodeContent::AwaitingIdentity)
                ) {
                    self.content.note_failed(input.node, error.clone());
                    self.events.push(AppEvent::ContentState {
                        node: input.node,
                        state: format!("failed: {error}"),
                    });
                }
                return vec![Effect::CloseContent { node: input.node }, Effect::Redraw];
            },
        };
        let fetch = self.fetch_page_effect(
            input.node,
            input.identity_url.clone(),
            input.requested_url,
            fetch::Visit::Open,
        );
        if !matches!(
            &fetch,
            Effect::FetchPage {
                identity: Some(_),
                ..
            }
        ) {
            let error = "could not mint Gemini client identity".to_string();
            self.content.note_failed(input.node, error.clone());
            self.events.push(AppEvent::ContentState {
                node: input.node,
                state: format!("failed: {error}"),
            });
            self.omnibar = OmnibarState::default();
            self.shell.close_omnibar();
            self.focus = FocusTarget::Graph(self.default_graph_pane());
            return vec![Effect::CloseContent { node: input.node }, Effect::Redraw];
        }

        if matches!(
            self.content.get(input.node),
            Some(crate::content::NodeContent::AwaitingIdentity)
        ) {
            self.content.note_requested(input.node);
            self.events.push(AppEvent::ContentState {
                node: input.node,
                state: "requested".to_string(),
            });
        }
        self.events.push(AppEvent::GeminiIdentityBound {
            node: input.node,
            origin,
        });
        self.omnibar = OmnibarState::default();
        self.recall.clear();
        self.recall_query.clear();
        self.shell.close_omnibar();
        self.focus = FocusTarget::Graph(self.default_graph_pane());
        vec![fetch, Effect::SaveSession, Effect::Redraw]
    }

    pub(super) fn commit_gemini_trust(
        &mut self,
        input: crate::ui::GeminiTrustPrompt,
    ) -> Vec<Effect> {
        if !self.omnibar.text().trim().eq_ignore_ascii_case("trust") {
            return vec![Effect::Redraw];
        }
        let current = self
            .graph_runtimes
            .graph_containing_member(input.node)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| {
                crate::browse::still_current(canvas, input.node, &input.requested_url)
            });
        if !current {
            self.omnibar = OmnibarState::default();
            self.shell.close_omnibar();
            self.focus = FocusTarget::Graph(self.default_graph_pane());
            return vec![Effect::Redraw];
        }

        if matches!(
            self.content.get(input.node),
            Some(crate::content::NodeContent::AwaitingTrust)
        ) {
            self.content.note_requested(input.node);
            self.events.push(AppEvent::ContentState {
                node: input.node,
                state: "requested".to_string(),
            });
        }
        self.omnibar = OmnibarState::default();
        self.recall.clear();
        self.recall_query.clear();
        self.shell.close_omnibar();
        self.focus = FocusTarget::Graph(self.default_graph_pane());
        vec![
            Effect::ReplaceGeminiTrust {
                node: input.node,
                fetch_url: input.fetch_url,
                owner_url: input.requested_url,
                target: input.target,
                pinned: input.pinned,
                seen: input.seen,
            },
            Effect::Redraw,
        ]
    }

    pub(in super::super) fn open_address(&mut self, url: String) -> Vec<Effect> {
        self.open_address_inner(url, Landing::Visit, None, fetch::Asker::person())
    }

    pub(in super::super) fn open_form_answer(
        &mut self,
        url: String,
        asker: fetch::Asker,
    ) -> Vec<Effect> {
        self.open_address_inner(url, Landing::Visit, None, asker)
    }

    pub(in super::super) fn open_address_from_link(
        &mut self,
        source: Uuid,
        url: String,
        new_surface: bool,
        asker: fetch::Asker,
    ) -> Vec<Effect> {
        self.open_address_beside(
            source,
            url,
            Landing::Link {
                source,
                new_surface,
            },
            asker,
        )
    }

    pub(in super::super) fn open_address_in_tile(
        &mut self,
        member: Uuid,
        url: String,
    ) -> Vec<Effect> {
        let asker = fetch::Asker::person();
        self.open_address_beside(member, url, Landing::Replace { member }, asker)
    }

    fn open_address_beside(
        &mut self,
        member: Uuid,
        url: String,
        landing: Landing,
        asker: fetch::Asker,
    ) -> Vec<Effect> {
        let Some(graph) = self.pane_or_unique_member_graph(member) else {
            return vec![Effect::Redraw];
        };
        let Some(pane) = self.graph_pane_for_navigation(graph) else {
            return vec![Effect::Redraw];
        };
        let mut effects = self.open_address_inner(url, landing, Some(pane), asker);
        if let Some(save) = self.graph_snapshot_save_effect(graph) {
            effects.push(save);
        }
        effects
    }

    fn open_address_inner(
        &mut self,
        url: String,
        landing: Landing,
        pane: Option<crate::panes::PaneId>,
        asker: fetch::Asker,
    ) -> Vec<Effect> {
        let url = crate::shell::practice_audio::normalize_recording_path(&url).unwrap_or(url);
        let local_recording = crate::shell::practice_audio::local_recording(&url).is_some();
        if let Some(domain) = url.strip_prefix(crate::resident_graph::ADDRESS_PREFIX) {
            return self.open_resident_graph(domain);
        }
        let saved = match crate::saved_sources::parse_address(&url) {
            Ok(Some(target)) if !self.saved_source_admitted(&target.key) => {
                return self.saved_source_refusal(
                    "This saved source is not attached in the current session".into(),
                );
            },
            Ok(target) => target,
            Err(error) => return self.saved_source_refusal(error),
        };
        if let Some(effects) = self.retained_clip_control(&url) {
            return effects;
        }
        let mut effects = self.invalidate_micron_submission();
        self.events.push(AppEvent::AddressOpened(url.clone()));
        if !local_recording && let Some(episode) = self.redshank_episode_for_address(&url) {
            effects.extend(self.open_redshank_episode(episode));
            return effects;
        }
        let pane = pane.unwrap_or_else(|| {
            self.focused_graph_pane()
                .unwrap_or_else(|| self.default_graph_pane())
        });
        if saved.is_some()
            && !self
                .graph_for_pane(pane)
                .and_then(|graph| self.graph_runtimes.get(graph))
                .is_some_and(|runtime| runtime.session == Some(self.session_id))
        {
            return self.saved_source_refusal("The reader view belongs to another session".into());
        }
        if saved.is_some() {
            self.reveal_pane(pane);
            self.focus = FocusTarget::Graph(pane);
        }
        let clip_read = matches!(
            crate::retained_clip::request(&url),
            Ok(Some(crate::retained_clip::ClipRequest::Read(_)))
        );
        let titan = url::Url::parse(&url).is_ok_and(|parsed| parsed.scheme() == "titan");
        let landing = match landing {
            Landing::Replace { member }
                if saved.is_some()
                    || self.is_file(member)
                    || local_recording
                    || clip_read
                    || titan
                    || crate::knot_authoring::parse_place_held_address(&url).is_some() =>
            {
                Landing::Visit
            },
            other => other,
        };
        let replaced = matches!(landing, Landing::Replace { .. });
        let link = match &landing {
            Landing::Link { source, new_surface } => Some((*source, *new_surface)),
            _ => None,
        };
        let Some(node) = self
            .with_graph_pane(pane, |canvas| match landing {
                Landing::Link {
                    source,
                    new_surface,
                } => canvas.follow_link(source, &url, new_surface),
                Landing::Replace { member } => leave_page(canvas, member, |canvas| {
                    canvas
                        .navigate_member(member, &url)
                        .then(|| url.clone())
                })
                .map(|_| member),
                Landing::Visit => {
                    let key = canvas.visit(&url);
                    canvas.graph().get_node(key).map(|node| node.id)
                },
            })
            .flatten()
        else {
            effects.push(Effect::Redraw);
            return effects;
        };
        self.page_opened(node, &url, link, asker);
        self.link_preview = None;
        self.drop_file_notice();
        self.history.visit(url.clone());
        effects.push(Effect::Redraw);
        if local_recording {
            self.reveal_pane(pane);
            self.focus = FocusTarget::Graph(pane);
            effects.extend(self.open_in_workbench());
            return effects;
        }
        if saved.is_some() {
            self.saved_readers.remove(&node);
            self.browser.entry(node).content_on = true;
            self.content.note_requested(node);
            effects.push(Effect::CloseContent { node });
            effects.push(Effect::SpawnContent { node, url });
            effects.push(Effect::SaveSession);
            return effects;
        }
        if clip_read {
            self.content.note_requested(node);
            effects.push(Effect::CloseContent { node });
            effects.push(Effect::SpawnContent { node, url });
            return effects;
        }
        if let Some((holder_root, _)) = crate::knot_authoring::parse_place_held_address(&url) {
            let mine = matches!(
                &self.place,
                crate::place::PlaceState::Offline { snapshot, .. }
                    if snapshot.personae_root == holder_root
            );
            if !mine && self.place.generation().is_none() {
                self.events.push(AppEvent::PlaceRefused(format!(
                    "{url} is held by another mere; no place is open to reach it"
                )));
                return effects;
            }
        }
        if replaced {
            effects.extend(self.forget_page(node));
            self.content.forget_fetched(node);
        }
        if titan {
            effects.extend(self.begin_smolweb_submission(Some(node), url));
        } else {
            if crate::browse::is_fetchable(&url) {
                let visit = fetch::Visit::Open;
                effects.push(self.fetch_page_effect(node, url.clone(), url.clone(), visit));
            }
            if replaced {
                effects.extend(match self.content.get(node) {
                    Some(_) => self.respawn_content(node, url),
                    None => self.request_node_content(node, url),
                });
                effects.push(Effect::SaveSession);
            }
        }
        effects
    }

    pub(super) fn invalidate_micron_submission(&mut self) -> Vec<Effect> {
        let Some(request) = self.active_smolweb_submission else {
            return Vec::new();
        };
        if self.micron_submission_sources.remove(&request).is_none() {
            return Vec::new();
        }
        self.active_smolweb_submission = None;
        if let crate::ui::OmnibarMode::SmolwebSubmissionResult(result) = &mut self.omnibar.mode {
            result.message = "Cancelled locally; the remote outcome may be unknown".into();
            self.recompute_omnibar_suggestions();
        }
        vec![Effect::CancelMicronSubmission { request }]
    }

    pub(in super::super) fn commit_content_navigation(
        &mut self,
        node: Uuid,
        url: String,
    ) -> Vec<Effect> {
        let before = self.page_scale(node);
        let mut effects = self.note_content_address(node, url);
        let scale = self.page_scale(node);
        if scale != before {
            effects.push(Effect::ScaleContent { node, scale });
        }
        effects
    }

    fn note_content_address(&mut self, member: Uuid, url: String) -> Vec<Effect> {
        if crate::shell::practice_audio::blocks_content_navigation(&url) {
            return Vec::new();
        }
        if let Some(effects) = self.retained_clip_control(&url) {
            return effects;
        }
        if self.owns_live_navigation(member) {
            return self.commit_live_page(member, url);
        }
        let Some(graph) = self.graph_runtimes.graph_containing_member(member) else {
            tracing::warn!(%member, %url, "content navigation named an unknown member");
            return Vec::new();
        };
        if self
            .graph_runtimes
            .canvas(graph)
            .and_then(|canvas| canvas.graph().get_node_by_id(member))
            .is_some_and(|(_, node)| node.url() == url)
        {
            return Vec::new();
        }
        let traversal = self.content.take_surface_traversal(member);
        let Some(canvas) = self.graph_runtimes.canvas_mut(graph) else {
            return Vec::new();
        };
        let traversed = traversal.is_some_and(|step| {
            if step.target != url
                || !canvas
                    .graph()
                    .get_node_by_id(member)
                    .is_some_and(|(_, node)| node.url() == step.from)
            {
                return false;
            }
            let actual = if step.back {
                canvas.member_history_back(member)
            } else {
                canvas.member_history_forward(member)
            };
            actual.as_deref() == Some(url.as_str())
        });
        if !traversed && !canvas.navigate_member(member, &url) {
            return Vec::new();
        }
        self.saved_readers.remove(&member);
        self.events
            .push(AppEvent::ContentNavigated { node: member, url });
        let mut effects = self.invalidate_document_find_for(member);
        effects.push(Effect::SaveSession);
        effects.push(Effect::Redraw);
        effects
    }

    pub(in super::super) fn set_content_title(
        &mut self,
        member: Uuid,
        title: String,
    ) -> Vec<Effect> {
        let member = self.surface_document(member);
        let Some(graph) = self.graph_runtimes.graph_containing_member(member) else {
            tracing::warn!(%member, "content title named an unknown member");
            return Vec::new();
        };
        let changed = self
            .graph_runtimes
            .canvas_mut(graph)
            .is_some_and(|canvas| canvas.set_node_title_for(member, title.clone()));
        if !changed {
            return Vec::new();
        }
        self.events.push(AppEvent::ContentTitleChanged {
            node: member,
            title,
        });
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(crate) fn nav_back(&mut self) -> Vec<Effect> {
        self.navigate_focused_lineage(true)
    }

    pub(crate) fn nav_forward(&mut self) -> Vec<Effect> {
        self.navigate_focused_lineage(false)
    }

    pub(super) fn navigate_focused_lineage(&mut self, back: bool) -> Vec<Effect> {
        let Some((node, _)) = self.browser_command_target() else {
            return vec![Effect::Redraw];
        };
        let session = self.focused_surface_session(node);
        if self.node_uses_web_surface(session) && self.reading.pages.contains(session) {
            return self.live_step(session, back);
        }
        if self.node_uses_web_surface(node) {
            if self.content.surface_traversal_pending(node) {
                return vec![Effect::Redraw];
            }
            let step = self
                .graph_runtimes
                .graph_containing_member(node)
                .and_then(|graph| self.graph_runtimes.canvas(graph))
                .and_then(|canvas| {
                    let (key, _) = canvas.graph().get_node_by_id(node)?;
                    let history = canvas.graph().node_history_projection(key);
                    let index = if back {
                        history.current_index.checked_sub(1)?
                    } else {
                        history.current_index.checked_add(1)?
                    };
                    Some((
                        history.entries.get(history.current_index)?.clone(),
                        history.entries.get(index)?.clone(),
                    ))
                });
            let Some((from, target)) = step else {
                return vec![Effect::Redraw];
            };
            self.content
                .begin_surface_traversal(node, from, target, back);
            self.content.note_surface_started(node);
            let mut effects = self.invalidate_document_find_for(node);
            effects.push(Effect::ControlContent {
                node,
                control: if back {
                    crate::action::ContentControl::Back
                } else {
                    crate::action::ContentControl::Forward
                },
            });
            effects.push(Effect::Redraw);
            return effects;
        }
        self.step_page(node, back)
    }

    pub(in super::super) fn step_page(&mut self, node: Uuid, back: bool) -> Vec<Effect> {
        self.step_page_by(node, back, 1)
    }

    pub(crate) fn step_page_by(&mut self, node: Uuid, back: bool, distance: usize) -> Vec<Effect> {
        let Some(graph) = self.graph_runtimes.graph_containing_member(node) else {
            return vec![Effect::Redraw];
        };
        let Some(url) = self.graph_runtimes.canvas_mut(graph).and_then(|canvas| {
            leave_page(canvas, node, |canvas| {
                // Multi-stop jumps are prevalidated against this projection.
                let mut url = None;
                for _ in 0..distance {
                    url = Some(if back {
                        canvas.member_history_back(node)?
                    } else {
                        canvas.member_history_forward(node)?
                    });
                }
                url
            })
        }) else {
            return vec![Effect::Redraw];
        };
        self.saved_readers.remove(&node);
        if back {
            self.events.push(AppEvent::NavigatedBack(url.clone()));
        } else {
            self.events.push(AppEvent::NavigatedForward(url.clone()));
        }
        self.link_preview = None;
        self.content.forget_fetched(node);
        let mut effects = self.invalidate_document_find_for(node);
        effects.push(Effect::SaveSession);
        if crate::browse::is_fetchable(&url) {
            let visit = fetch::Visit::Return;
            effects.push(self.fetch_page_effect(node, url.clone(), url.clone(), visit));
        }
        effects.extend(self.respawn_content(node, url));
        effects.push(Effect::Redraw);
        effects
    }

    pub(crate) fn node_uses_web_surface(&self, node: Uuid) -> bool {
        self.content
            .facts(node)
            .is_some_and(|facts| facts.lane == crate::content::ContentLane::Surface)
    }

    pub(in super::super) fn reseed_layout(&mut self) -> Vec<Effect> {
        if self.graph_runtimes.reseed() {
            self.events.push(AppEvent::LayoutReseeded);
            vec![Effect::Redraw]
        } else {
            Vec::new()
        }
    }
}
