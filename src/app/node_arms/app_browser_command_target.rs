use super::*;
use crate::app::collections;

impl App {
    pub(crate) fn web_page_member(&self) -> Option<Uuid> {
        let (member, address) = self.browser_command_target()?;
        let url = url::Url::parse(&address).ok()?;
        matches!(url.scheme(), "http" | "https").then_some(member)
    }

    pub(crate) fn page_practice_target(&self) -> Option<Uuid> {
        self.web_page_member()
            .map(|member| self.focused_surface_session(member))
            .filter(|session| {
                self.content
                    .facts(*session)
                    .is_some_and(|facts| facts.engine == inker::routing::ENGINE_SCRYING_WEB)
            })
    }

    pub(crate) fn browser_command_target(&self) -> Option<(Uuid, String)> {
        if let Some(target) = self.focused_read_target()
            && self.node_uses_web_surface(target.member)
        {
            let current = self.live_document(target);
            let graph = self.graph_runtimes.graph_containing_member(target.member)?;
            let canvas = self.graph_runtimes.canvas(graph)?;
            let (_, node) = canvas.graph().get_node_by_id(current)?;
            return Some((current, node.url().to_owned()));
        }
        let content_member = match self.focus {
            FocusTarget::Content { node, .. } => Some(node),
            _ => None,
        };
        let member = content_member
            .or_else(|| {
                self.active_pane
                    .and_then(|pane| {
                        self.pane_context
                            .resolve_context(
                                pane,
                                &crate::panes::ContextBinding::Own,
                                crate::panes::SourceSelector::Graph,
                            )
                            .or_else(|| self.follower_context(pane))
                    })
                    .and_then(|context| context.member)
            })
            .or_else(|| self.graph_runtimes.focused_member())?;
        let canvas = self
            .graph_runtimes
            .graph_containing_member(member)
            .and_then(|graph| self.graph_runtimes.canvas(graph))?;
        let (_, node) = canvas.graph().get_node_by_id(member)?;
        Some((member, node.url().to_string()))
    }

    pub(in super::super) fn member_address(&self, member: Uuid) -> Option<&str> {
        let graph = self.graph_runtimes.graph_containing_member(member)?;
        let (_, node) = self
            .graph_runtimes
            .canvas(graph)?
            .graph()
            .get_node_by_id(member)?;
        Some(node.url())
    }

    pub(crate) fn focused_can_back(&self) -> bool {
        self.browser_command_target()
            .is_some_and(|(node, _)| self.member_can_back(node))
    }

    pub(crate) fn member_can_back(&self, node: Uuid) -> bool {
        let session = self.focused_surface_session(node);
        if self.node_uses_web_surface(session)
            && let Some(enabled) = self.live_can_step(session, true)
        {
            return enabled;
        }
        if self.content.surface_traversal_pending(node) {
            return false;
        }
        self.graph_runtimes
            .graph_containing_member(node)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| canvas.member_can_back(node))
    }

    pub(crate) fn focused_can_forward(&self) -> bool {
        self.browser_command_target()
            .is_some_and(|(node, _)| self.member_can_forward(node))
    }

    pub(crate) fn member_can_forward(&self, node: Uuid) -> bool {
        let session = self.focused_surface_session(node);
        if self.node_uses_web_surface(session)
            && let Some(enabled) = self.live_can_step(session, false)
        {
            return enabled;
        }
        if self.content.surface_traversal_pending(node) {
            return false;
        }
        self.graph_runtimes
            .graph_containing_member(node)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| canvas.member_can_forward(node))
    }

    pub(crate) fn node_is_kept(&self, member: Uuid) -> bool {
        self.graph_runtimes
            .graph_containing_member(member)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| {
                crate::surface_controls::read(
                    canvas.graph(),
                    member,
                    crate::surface_controls::Control::Keep,
                )
            })
    }

    pub(in super::super) fn keep_node(&mut self, member: Uuid) -> Vec<Effect> {
        if self.node_is_kept(member) {
            return vec![Effect::Redraw];
        }
        let changed = self
            .graph_runtimes
            .graph_containing_member(member)
            .and_then(|graph| self.graph_runtimes.canvas_mut(graph))
            .is_some_and(|canvas| {
                crate::surface_controls::set(
                    canvas,
                    member,
                    crate::surface_controls::Control::Keep,
                    true,
                )
            });
        if !changed {
            return vec![Effect::Redraw];
        }
        self.events.push(AppEvent::NodeKept(member));
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(crate) fn set_link_preview(&mut self, preview: Option<String>) -> bool {
        if self.link_preview == preview {
            false
        } else {
            self.link_preview = preview;
            true
        }
    }

    pub(in super::super) fn delete_focused_node(&mut self) -> Vec<Effect> {
        let record = self.graph_runtimes.focused_member().and_then(|m| {
            let graph = self.graph_runtimes.graph();
            let (key, node) = graph.get_node_by_id(m)?;
            let title = node.title.trim();
            let held = self.graph_runtimes.facets().facets_of(&m);
            let links = collections::kept_collection_links(graph, key)
                .map(|links| (collections::KEPT_LINKS.to_owned(), links));
            let facets = (held.is_some() || links.is_some()).then(|| {
                let held = held.into_iter().flat_map(|facets| facets.iter());
                serde_json::Value::Object(
                    held.map(|(id, value)| (id.as_str().to_string(), value.clone()))
                        .chain(links)
                        .collect(),
                )
            });
            Some(crate::action::RemovedRecord {
                node_id: node.id,
                url: node.url().to_string(),
                title: (!title.is_empty() && title != node.url()).then(|| title.to_string()),
                tags: crate::content_tags::content_tags(graph, key)
                    .into_iter()
                    .collect(),
                deleted_at_ms: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0),
                nested: node.nested.as_ref().map(|log| log.as_str().to_string()),
                facets,
            })
        });
        let Some(record) = record else {
            return vec![Effect::Redraw];
        };
        let feed_entries = self.feeds.entry_members(record.node_id);
        if let Some(log_id) = &record.nested
            && let Err(err) = crate::denizen::archive_world(&self.session_dir(), log_id)
        {
            tracing::warn!(%err, log_id, "world archive failed; delete aborted");
            return vec![Effect::Redraw];
        }
        let Some(member) = self.graph_runtimes.remove_focused() else {
            if let Some(log_id) = &record.nested {
                let _ = crate::denizen::unarchive_world(&self.session_dir(), log_id);
            }
            return vec![Effect::Redraw];
        };
        self.feeds.forget_member(member);
        for entry in feed_entries {
            if let Some(graph) = self.graph_runtimes.graph_containing_member(entry)
                && let Some(canvas) = self.graph_runtimes.canvas_mut(graph)
            {
                let (_, _, unread) = self.feeds.surface_flags(entry);
                crate::surface_controls::set(
                    canvas,
                    entry,
                    crate::surface_controls::Control::Unread,
                    unread,
                );
            }
        }
        if self.denizens.residents.remove(&member).is_some() {
            let sdir = self.session_dir();
            self.denizens = crate::denizen::rebuild(
                self.graph_runtimes.facets(),
                self.graph_runtimes.graph(),
                &sdir,
                self.personae_root(),
            );
        }
        for runtime in self.forme_runtimes.iter_mut() {
            let w = &mut runtime.workbench;
            for view in w.open_members() {
                if w.document_for_view(view) == member {
                    w.close_tile(view);
                }
            }
        }
        self.content.forget_node(member);
        self.events.push(AppEvent::NodeRemoved(record.url.clone()));
        vec![
            Effect::RecordDeleted { record },
            Effect::CloseContent { node: member },
            Effect::SaveSession,
            Effect::Redraw,
        ]
    }

    pub(in super::super) fn recover_deleted_node(&mut self, id: Uuid) -> Vec<Effect> {
        let Some(record) = self.removed.iter().find(|r| r.node_id == id).cloned() else {
            return vec![Effect::Redraw];
        };
        let descriptive_tags: Vec<String> = record
            .tags
            .iter()
            .filter(|label| !crate::surface_controls::is_legacy_label(label))
            .cloned()
            .collect();
        let member = self.graph_runtimes.recover_node(
            record.node_id,
            &record.url,
            record.title.as_deref(),
            &descriptive_tags,
        );
        (
            self.watches,
            self.app_watches,
            self.time_watches,
            self.deadbands,
        ) = crate::denizen::load_watches(&self.session_dir());
        if let Some(serde_json::Value::Object(map)) = &record.facets {
            for (facet_id, value) in map {
                if facet_id == collections::KEPT_LINKS {
                    self.restore_collection_links(member, value);
                    continue;
                }
                if let Err(error) = self.graph_runtimes.edit_facets(|facets| {
                    facets.set(
                        member,
                        periplus::FacetId::new(facet_id.as_str()),
                        value.clone(),
                        &periplus::AcceptAll,
                    )
                }) {
                    tracing::warn!(%member, %error, "could not restore a retained node facet");
                }
            }
        }
        if let Some(graph) = self.graph_runtimes.graph_containing_member(member)
            && let Some(canvas) = self.graph_runtimes.canvas_mut(graph)
        {
            crate::surface_controls::preserve_recycle_labels(canvas, member, &record.tags);
        }
        self.reconcile_feed_tags();
        if let Some(log_id) = &record.nested {
            let sdir = self.session_dir();
            if let Err(err) = crate::denizen::unarchive_world(&sdir, log_id) {
                tracing::warn!(%err, log_id, "world unarchive failed; recovering empty");
            }
            let _ = self
                .graph_runtimes
                .set_node_nested_for(member, Some(kernel::graph::LogId::new(log_id.clone())));
            self.denizens = crate::denizen::rebuild(
                self.graph_runtimes.facets(),
                self.graph_runtimes.graph(),
                &sdir,
                self.personae_root(),
            );
            (
                self.watches,
                self.app_watches,
                self.time_watches,
                self.deadbands,
            ) = crate::denizen::load_watches(&sdir);
        }
        self.graph_runtimes.center_on_selected();
        self.history.visit(record.url.clone());
        self.events
            .push(AppEvent::NodeRecovered(record.url.clone()));
        let mut effects = vec![Effect::SaveSession, Effect::Redraw];
        if crate::browse::is_fetchable(&record.url) {
            effects.push(self.fetch_page_effect(
                member,
                record.url.clone(),
                record.url.clone(),
                fetch::Visit::Open,
            ));
        }
        effects
    }

    pub(in super::super) fn set_viewer_override(
        &mut self,
        member: Uuid,
        viewer: Option<String>,
    ) -> Vec<Effect> {
        let viewer = super::super::canonical_viewer_override(viewer);
        self.browser.entry(member).viewer_override = viewer.clone();
        self.events.push(AppEvent::ViewerChanged {
            node: member,
            viewer: viewer.clone().unwrap_or_else(|| "auto".to_string()),
        });
        let mut effects = Vec::new();
        if matches!(
            self.content.get(member),
            Some(
                crate::content::NodeContent::Live
                    | crate::content::NodeContent::Requested
                    | crate::content::NodeContent::Failed(_)
            )
        ) && let Some(url) = self
            .graph_runtimes
            .graph_containing_member(member)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .and_then(|canvas| canvas.graph().get_node_by_id(member))
            .map(|(_, node)| node.url().to_string())
        {
            self.content.note_requested(member);
            self.events.push(AppEvent::ContentState {
                node: member,
                state: "requested".to_string(),
            });
            effects.push(Effect::CloseContent { node: member });
            effects.push(Effect::SpawnContent { node: member, url });
        }
        effects.push(Effect::SaveSession);
        effects.push(Effect::Redraw);
        effects
    }

    pub(crate) fn page_zoom_offered(&self, member: Uuid) -> bool {
        let member = self.focused_surface_session(member);
        matches!(
            self.content.get(member),
            Some(crate::content::NodeContent::Live)
        ) && self.content.offers(member, inker::webcue::Feature::Zoom)
    }

    pub(crate) fn requested_page_scale(&self, member: Uuid) -> f32 {
        let session = self.focused_surface_session(member);
        if let Some(view) = self.content.live_views.get(&session) {
            return view.scale.unwrap_or(super::super::PAGE_ZOOM_DEFAULT);
        }
        self.browser
            .get(member)
            .and_then(|state| state.page_scale)
            .unwrap_or(super::super::PAGE_ZOOM_DEFAULT)
    }

    pub(in super::super) fn page_zoom_in(&mut self, member: Uuid) -> Vec<Effect> {
        if !self.refuse_unzoomable(member) {
            return vec![Effect::Redraw];
        }
        match PAGE_ZOOM_LADDER
            .iter()
            .copied()
            .find(|rung| *rung > self.requested_page_scale(member) + PAGE_ZOOM_RUNG_EPSILON)
        {
            Some(rung) => self.set_page_scale(member, Some(rung)),
            None => {
                self.note_page_zoom_refusal("already at the ladder's largest scale");
                vec![Effect::Redraw]
            },
        }
    }

    pub(in super::super) fn page_zoom_out(&mut self, member: Uuid) -> Vec<Effect> {
        if !self.refuse_unzoomable(member) {
            return vec![Effect::Redraw];
        }
        match PAGE_ZOOM_LADDER
            .iter()
            .copied()
            .rev()
            .find(|rung| *rung < self.requested_page_scale(member) - PAGE_ZOOM_RUNG_EPSILON)
        {
            Some(rung) => self.set_page_scale(member, Some(rung)),
            None => {
                self.note_page_zoom_refusal("already at the ladder's smallest scale");
                vec![Effect::Redraw]
            },
        }
    }

    pub(in super::super) fn page_zoom_reset(&mut self, member: Uuid) -> Vec<Effect> {
        if !self.refuse_unzoomable(member) {
            return vec![Effect::Redraw];
        }
        self.set_page_scale(member, None)
    }

    pub(super) fn set_page_scale(&mut self, member: Uuid, scale: Option<f32>) -> Vec<Effect> {
        let session = self.focused_surface_session(member);
        if let Some(view) = self.content.live_views.get_mut(&session) {
            view.scale = scale;
        } else {
            self.browser.entry(member).page_scale = scale;
        }
        self.events.push(AppEvent::PageZoomChanged {
            node: member,
            percent: super::super::page_zoom_percent(scale),
        });
        vec![
            Effect::ScaleContent {
                node: session,
                scale: scale.unwrap_or(super::super::PAGE_ZOOM_DEFAULT),
            },
            Effect::SaveSession,
            Effect::Redraw,
        ]
    }
}
