use std::collections::BTreeSet;

use pandect::{HistorySessions, NewTileOpens, PersonaId};

use super::App;
use crate::action::{Action, Effect, SpaceRef};
use crate::history_page::reader::{
    CurrentSessionInput, DigestCache, DigestRequest, build_model, now_epoch_ms,
    reading_entries_from_state,
};
use crate::history_page::{EffectiveHistoryConfig, HistoryPageAction, HistoryPageModel};
use crate::panes::{PaneContent, PaneId};
use crate::surface::FocusTarget;
use crate::ui::OmnibarState;

impl App {
    pub fn effective_history_config(&self) -> EffectiveHistoryConfig {
        EffectiveHistoryConfig::from_settings(&self.shell_chrome_config().history_page)
    }

    /// Returns the visible Read pane in the primary window when one is showing.
    pub fn history_page_read_pane(&self) -> Option<PaneId> {
        if let Some(maximized) = self.maximized {
            return (self.space_of(maximized) == Some(SpaceRef::Primary)
                && self.pane_content(maximized) == Some(&PaneContent::Workbench))
            .then_some(maximized);
        }
        if let Some(active) = self.active_pane
            && self.space_of(active) == Some(SpaceRef::Primary)
            && self.frisket.showing(active)
            && self.pane_content(active) == Some(&PaneContent::Workbench)
        {
            return Some(active);
        }
        self.frisket.iter_leaves().find_map(|(pane, content, _)| {
            (matches!(content, PaneContent::Workbench) && self.frisket.showing(pane))
                .then_some(pane)
        })
    }

    pub(crate) fn current_persona_id(&self) -> PersonaId {
        self.sessions
            .get(self.session_id)
            .map(|manifest| manifest.persona_id)
            .unwrap_or_else(PersonaId::default_persona)
    }

    pub(crate) fn build_history_digest_request(
        &self,
        generation: u64,
        user_initiated: bool,
    ) -> DigestRequest {
        let config = self.effective_history_config();
        let removed_node_ids: BTreeSet<String> = self
            .removed
            .iter()
            .map(|record| record.node_id.to_string())
            .collect();
        let active_node_id = self
            .browser_command_target()
            .map(|(member, _)| member.to_string());
        let reading = reading_entries_from_state(&self.reading);
        let current = CurrentSessionInput::from_graph(
            self.session_id,
            self.session_label(self.session_id),
            self.current_persona_id(),
            self.graph_runtimes.graph(),
            removed_node_ids,
            active_node_id,
            reading,
        );
        DigestRequest {
            generation,
            user_initiated,
            config,
            data_root: self.data_root.clone(),
            current,
            now_ms: self.now_ms.unwrap_or_else(now_epoch_ms),
        }
    }

    /// Synchronous helper for tests or headless callers without a Shell worker.
    #[cfg(test)]
    pub(crate) fn compute_history_page_now(&mut self, cache: &mut DigestCache) {
        if !self.history_page.open {
            return;
        }
        let req = self.build_history_digest_request(self.history_page.generation, true);
        let model = build_model(cache, &req);
        let _ = self.accept_history_page(req.generation, true, model);
    }

    pub(super) fn open_history_new_tile(&mut self) -> Vec<Effect> {
        let cfg = self.effective_history_config();
        if cfg.open == NewTileOpens::AddressBar {
            let effects = self.open_omnibar(false);
            self.omnibar.new_tile = true;
            self.omnibar.web = Some(self.history_web_lane());
            return effects;
        }

        if self.history_page.open {
            self.history_page.focused_control = None;
            let effects = self.open_omnibar(false);
            self.omnibar.new_tile = true;
            self.omnibar.web = Some(self.history_web_lane());
            return effects;
        }

        let prior_focus = if self.focus == FocusTarget::Chrome {
            self.focus_after_omnibar()
        } else {
            self.focus
        };
        let prior_pane = self.active_pane;
        self.history_page.open = true;
        self.history_page.return_focus = Some(prior_focus);
        self.history_page.return_active_pane = Some(prior_pane);
        self.history_page.focused_control = None;
        self.history_page.pending_model = None;

        let mut effects = if cfg.address_bar {
            let fx = self.open_omnibar(false);
            self.omnibar.new_tile = true;
            self.omnibar.web = Some(self.history_web_lane());
            fx
        } else {
            let mut fx = self.cancel_smolweb_conversation();
            self.reading.scope.editing_location = false;
            self.omnibar = OmnibarState::default();
            self.recall.clear();
            self.recall_query.clear();
            self.shell.close_omnibar();
            self.focus = FocusTarget::Chrome;
            fx.push(Effect::Redraw);
            fx
        };

        if cfg.all_sections_off() {
            self.history_page.loading = false;
            self.history_page.model = HistoryPageModel {
                scope: cfg.sessions,
                ..Default::default()
            };
        } else {
            self.request_history_refresh(true, &mut effects);
        }
        effects
    }

    fn history_web_lane(&self) -> crate::ui::web_search::WebLane {
        crate::ui::web_search::WebLane::resolve(&self.shell_chrome_config().omnibar, true)
    }

    pub(crate) fn request_history_refresh(
        &mut self,
        user_initiated: bool,
        effects: &mut Vec<Effect>,
    ) {
        if !self.history_page.open {
            return;
        }
        let cfg = self.effective_history_config();
        if cfg.all_sections_off() {
            self.history_page.loading = false;
            self.history_page.pending_model = None;
            return;
        }
        self.history_page.generation = self.history_page.generation.wrapping_add(1);
        let generation = self.history_page.generation;
        self.history_page.loading = true;
        effects.push(Effect::RefreshHistoryPage {
            generation,
            user_initiated,
        });
    }

    pub(super) fn dismiss_history_page_restoring_focus(&mut self) {
        if !self.history_page.open {
            return;
        }
        let (saved_focus, saved_pane) = self.history_page.close();
        if let Some(pane) = saved_pane {
            self.active_pane = pane;
        }
        if let Some(focus) = saved_focus {
            self.focus = focus;
        }
    }

    pub(super) fn accept_history_page(
        &mut self,
        generation: u64,
        user_initiated: bool,
        model: HistoryPageModel,
    ) -> Vec<Effect> {
        if !self.history_page.open || generation != self.history_page.generation {
            return Vec::new();
        }
        self.history_page.loading = false;
        let cfg = self.effective_history_config();
        if !user_initiated
            && self.history_page.pointer_inside
            && self.history_page.model.has_shown_rows(&cfg)
        {
            self.history_page.pending_model = Some(model);
            return Vec::new();
        }
        self.history_page.pending_model = None;
        self.history_page.model = model;
        let count = self.history_page.model.interactive_actions(&cfg).len();
        if let Some(idx) = self.history_page.focused_control
            && idx >= count
        {
            self.history_page.focused_control = count.checked_sub(1);
        }
        vec![Effect::Redraw]
    }

    pub(super) fn history_page_action(&mut self, action: HistoryPageAction) -> Vec<Effect> {
        match action {
            HistoryPageAction::Close => self.close_omnibar(),
            HistoryPageAction::SetSessions(sessions) => self.set_history_page_sessions(sessions),
            HistoryPageAction::OpenAddress(url) => {
                self.close_history_and_omnibar_for_commit();
                self.open_omnibar_address(url, true, None)
            },
            HistoryPageAction::OpenUnfinished(target) => {
                self.close_history_and_omnibar_for_commit();
                let in_current = target.session == self.session_id
                    && self
                        .graph_runtimes
                        .graph()
                        .get_node_by_id(target.member)
                        .is_some();
                let mut fx = if in_current {
                    self.read_graph_member(target.member)
                } else {
                    self.open_omnibar_address(target.url, true, None)
                };
                if let Some(rt) = self.focused_read_target() {
                    if let Some(y) = target.scroll_y.filter(|y| y.is_finite() && *y > 0.0) {
                        self.reading.pending_scroll_restore.insert(rt.member, y);
                    }
                    if let Some(anchor) = target.anchor {
                        self.reading.anchors.insert(rt, anchor.clone());
                        fx.push(Effect::RestoreReadingAnchor { target: rt, anchor });
                        fx.push(Effect::SaveReadingPreferences);
                    }
                }
                fx
            },
            HistoryPageAction::MarkDone { session, member } => {
                self.history_page
                    .model
                    .unfinished
                    .retain(|row| !(row.session == session && row.member == member));
                self.history_page.generation = self.history_page.generation.wrapping_add(1);
                let generation = self.history_page.generation;
                if session == self.session_id {
                    self.reading.mark_member_done(member);
                    vec![
                        Effect::SaveReadingPreferences,
                        Effect::RefreshHistoryPage {
                            generation,
                            user_initiated: true,
                        },
                        Effect::Redraw,
                    ]
                } else {
                    vec![
                        Effect::MarkForeignReadingDone {
                            session,
                            member,
                            generation,
                        },
                        Effect::Redraw,
                    ]
                }
            },
            HistoryPageAction::OpenSession(id) => {
                self.close_history_and_omnibar_for_commit();
                self.update(Action::SwitchSession(id))
            },
            HistoryPageAction::StepFocus(delta) => {
                self.step_history_focus(delta);
                vec![Effect::Redraw]
            },
            HistoryPageAction::ActivateFocused => {
                let cfg = self.effective_history_config();
                let actions = self.history_page.model.interactive_actions(&cfg);
                let Some(idx) = self.history_page.focused_control else {
                    return vec![Effect::Redraw];
                };
                let Some(chosen) = actions.get(idx).cloned() else {
                    return vec![Effect::Redraw];
                };
                self.history_page_action(chosen)
            },
        }
    }

    fn close_history_and_omnibar_for_commit(&mut self) {
        self.reading.scope.editing_location = false;
        self.omnibar = OmnibarState::default();
        self.recall.clear();
        self.recall_query.clear();
        self.shell.close_omnibar();
        self.dismiss_history_page_restoring_focus();
    }

    fn set_history_page_sessions(&mut self, sessions: HistorySessions) -> Vec<Effect> {
        let mut chrome = self.shell_chrome_config().clone();
        chrome.history_page.sessions = sessions;
        self.set_shell_chrome_config(chrome);
        let mut effects = vec![Effect::SetHistoryPageSessions(sessions)];
        self.request_history_refresh(true, &mut effects);
        effects.push(Effect::Redraw);
        effects
    }

    fn step_history_focus(&mut self, delta: isize) {
        let cfg = self.effective_history_config();
        let count = self.history_page.model.interactive_actions(&cfg).len();
        if count == 0 {
            self.history_page.focused_control = None;
            return;
        }
        let has_omnibar = cfg.address_bar && self.omnibar.open;
        if has_omnibar {
            let total = (count + 1) as isize;
            let current = match self.history_page.focused_control {
                None => 0isize,
                Some(i) => (i + 1) as isize,
            };
            let next = (current + delta).rem_euclid(total) as usize;
            self.history_page.focused_control = if next == 0 { None } else { Some(next - 1) };
        } else {
            let total = count as isize;
            let current = match self.history_page.focused_control {
                None => {
                    self.history_page.focused_control =
                        Some(if delta >= 0 { 0 } else { count - 1 });
                    return;
                },
                Some(i) => i as isize,
            };
            let next = (current + delta).rem_euclid(total) as usize;
            self.history_page.focused_control = Some(next);
        }
    }
}
