use super::*;

impl App {
    pub(super) fn refuse_unzoomable(&mut self, member: Uuid) -> bool {
        let member = self.focused_surface_session(member);
        if !matches!(
            self.content.get(member),
            Some(crate::content::NodeContent::Live)
        ) {
            self.note_page_zoom_refusal("the node has no live document");
            return false;
        }
        let Some(status) = self
            .content
            .facts(member)
            .map(|facts| facts.capabilities.page_zoom.clone())
        else {
            self.note_page_zoom_refusal("live engine did not report document capabilities");
            return false;
        };
        if !status.is_available() {
            self.events.push(AppEvent::AffordanceUnavailable {
                what: "page-zoom",
                target: status.describe(),
            });
            return false;
        }
        true
    }

    pub(super) fn note_page_zoom_refusal(&mut self, reason: &str) {
        self.events.push(AppEvent::AffordanceUnavailable {
            what: "page-zoom",
            target: reason.to_string(),
        });
    }

    pub(in super::super) fn toggle_node_content(&mut self) -> Vec<Effect> {
        let Some(target) = self.browser_command_target() else {
            return Vec::new();
        };
        let (node, url) = target;
        if self.content.flip_spawns(node) {
            self.request_node_content(node, url)
        } else {
            self.content.note_closed(node);
            self.events.push(AppEvent::ContentState {
                node,
                state: "closed".to_string(),
            });
            let mut effects = self.invalidate_document_find_for(node);
            effects.push(Effect::CloseContent { node });
            effects.push(Effect::Redraw);
            effects
        }
    }

    pub(in super::super) fn request_node_content(
        &mut self,
        node: Uuid,
        url: String,
    ) -> Vec<Effect> {
        self.content.note_requested(node);
        self.events.push(AppEvent::ContentState {
            node,
            state: "requested".into(),
        });
        vec![Effect::SpawnContent { node, url }, Effect::Redraw]
    }

    pub(in super::super) fn reload_focused(&mut self) -> Vec<Effect> {
        let Some(target) = self.browser_command_target() else {
            return vec![Effect::Redraw];
        };
        let (node, url) = target;
        self.events.push(AppEvent::Reloaded(url.clone()));
        if let Some(view) = self.focused_source()
            && self.refresh_source(node, view)
        {
            return vec![Effect::Redraw];
        }
        let session = self.focused_surface_session(node);
        if self.reading.pages.contains(session) && self.node_uses_web_surface(session) {
            self.content.take_surface_traversal(session);
            return self.send_live_control(session, crate::action::ContentControl::Reload);
        }
        if session != node
            && matches!(
                self.content.get(session),
                Some(
                    crate::content::NodeContent::Failed(_)
                        | crate::content::NodeContent::Refused(_)
                )
            )
        {
            self.content.note_closed(session);
            return vec![Effect::Redraw];
        }
        let mut find_effects = self.forget_page(node);
        find_effects.extend(self.invalidate_micron_submission());

        if self.node_uses_web_surface(node) {
            self.content.note_surface_started(node);
            find_effects.push(Effect::ControlContent {
                node,
                control: crate::action::ContentControl::Reload,
            });
            find_effects.push(Effect::Redraw);
            return find_effects;
        }

        self.content.forget_fetched(node);
        let mut effects = find_effects;
        if crate::browse::is_fetchable(&url) {
            let visit = fetch::Visit::Reload;
            effects.push(self.fetch_page_effect(node, url.clone(), url.clone(), visit));
        }
        effects.extend(self.respawn_content(node, url));
        effects.push(Effect::Redraw);
        effects
    }

    pub(in super::super) fn forget_page(&mut self, node: Uuid) -> Vec<Effect> {
        self.saved_readers.remove(&node);
        self.link_preview = None;
        self.content.take_surface_traversal(node);
        self.invalidate_document_find_for(node)
    }

    pub(in super::super) fn respawn_content(&mut self, node: Uuid, url: String) -> Vec<Effect> {
        if !matches!(
            self.content.get(node),
            Some(
                crate::content::NodeContent::Live
                    | crate::content::NodeContent::Requested
                    | crate::content::NodeContent::Failed(_)
                    | crate::content::NodeContent::Refused(_)
            )
        ) {
            return Vec::new();
        }
        self.content.note_requested(node);
        self.events.push(AppEvent::ContentState {
            node,
            state: "requested".to_string(),
        });
        vec![
            Effect::CloseContent { node },
            Effect::SpawnContent { node, url },
        ]
    }

    pub(in super::super) fn stop_focused(&mut self) -> Vec<Effect> {
        let Some((node, _)) = self.browser_command_target() else {
            return vec![Effect::Redraw];
        };
        self.link_preview = None;
        let node = self.focused_page_session(node);
        if let Some(request) = self.content.active_fetch(node) {
            if self.content.stop_fetch(node, request) {
                self.events.push(AppEvent::ContentState {
                    node,
                    state: "stopped".to_string(),
                });
                return vec![Effect::CancelPage { request, node }, Effect::Redraw];
            }
        }
        if self.node_uses_web_surface(node) && self.content.fetch_in_progress(node) {
            self.content.note_surface_stopped(node);
            self.events.push(AppEvent::ContentState {
                node,
                state: "stopped".to_string(),
            });
            return vec![
                Effect::ControlContent {
                    node,
                    control: crate::action::ContentControl::Stop,
                },
                Effect::Redraw,
            ];
        }
        vec![Effect::Redraw]
    }

    pub(super) fn open_omnibar_address(
        &mut self,
        url: String,
        reading: bool,
        page: Option<crate::ui::AddressPage>,
    ) -> Vec<Effect> {
        let start = self.events.len();
        let tile = page.map(|page| page.node);
        let source = page.is_some_and(|page| {
            let prior = std::mem::replace(&mut self.focus, page.focus);
            let source = self.focused_source();
            self.focus = prior;
            source.is_some()
        });
        if let Some(page) = page
            && crate::shell::web_link(&url)
        {
            let prior = self.focus;
            self.focus = page.focus;
            let view = self.focused_surface_session(page.node);
            if self.reading.pages.contains(view) && self.node_uses_web_surface(view) {
                self.events.push(AppEvent::AddressOpened(url.clone()));
                self.content.take_surface_traversal(view);
                return self.send_live_control(view, crate::action::ContentControl::Navigate(url));
            }
            self.focus = prior;
        }
        let mut effects = match tile {
            Some(node) => self.open_address_in_tile(node, url.clone()),
            None => self.update(Action::OpenAddress(url.clone())),
        };
        let admitted = self.events[start..]
            .iter()
            .any(|event| matches!(event, AppEvent::AddressOpened(address) if address == &url));
        let replaced = tile.is_some_and(|node| {
            self.graph_runtimes
                .graph_containing_member(node)
                .and_then(|graph| self.graph_runtimes.canvas(graph))
                .and_then(|canvas| canvas.graph().get_node_by_id(node))
                .is_some_and(|(_, node)| node.url() == url)
        });
        if let Some(page) = page.filter(|_| admitted && replaced && !source) {
            self.focus = page.focus;
        } else if (reading || tile.is_some()) && admitted {
            let pane = self
                .focused_graph_pane()
                .unwrap_or_else(|| self.default_graph_pane());
            let member = tile
                .filter(|_| replaced)
                .or_else(|| self.graph_pane_focused_member(pane));
            if let Some(member) = member {
                effects.extend(self.read_graph_member(member));
            }
        }
        effects
    }
}
