#[path = "research_row_fit.rs"]
mod research_row_fit;

use crate::action::{Action, CaretMove, Effect};
use crate::observe::AppEvent;
use crate::shell_services::{ShellIntent, ShellOutcome};
use crate::surface::FocusTarget;
use crate::ui::{OmnibarMode, OmnibarState, Suggestion, recompute_suggestions_with_limit};

use super::App;

const MIN_RECALL_CHARS: usize = 2;

fn captured_page_scope(snapshot: &crate::place::OfflinePlaceSnapshot) -> (String, bool) {
    match &snapshot.captured_selection {
        crate::place::CapturedCollectionSelection::AllEffective => {
            ("Captured pages: all shared captures".to_string(), true)
        },
        crate::place::CapturedCollectionSelection::Collection {
            status: crate::place::CapturedCollectionSelectionStatus::Ready { name, .. },
            ..
        } => (format!("Captured pages: {name}"), true),
        crate::place::CapturedCollectionSelection::Collection {
            status: crate::place::CapturedCollectionSelectionStatus::Stale { .. },
            ..
        } => (
            "Captured collection is stale; use its latest version".to_string(),
            false,
        ),
        crate::place::CapturedCollectionSelection::Collection {
            status: crate::place::CapturedCollectionSelectionStatus::Unavailable,
            ..
        } => ("Captured collection is unavailable".to_string(), false),
        crate::place::CapturedCollectionSelection::Collection {
            status: crate::place::CapturedCollectionSelectionStatus::ForeignMoot,
            ..
        } => (
            "Captured collection is unavailable for this place".to_string(),
            false,
        ),
    }
}

impl App {
    pub(super) fn recompute_omnibar_suggestions(&mut self) {
        let started = std::time::Instant::now();
        let mut refit = false;
        let chrome = self.shell_chrome_config().clone();
        let row_limit = crate::ui::visible_row_limit(
            chrome.omnibar.row_limit,
            &chrome.omnibar.placement,
            self.viewport.1 / chrome.layout_scale(0),
            chrome.appearance.ui_zoom,
        );
        let context_rows = self.omnibar.context.as_ref().map(|_| chrome.omnibar.context_rows);
        let row_limit = context_rows.map_or(row_limit, |rows| row_limit.min(rows));
        if let OmnibarMode::CatalogueSites {subject}=self.omnibar.mode {
            self.recompute_catalogue_suggestions(subject,row_limit);return;
        }
        if matches!(self.omnibar.mode, OmnibarMode::SavedSources) {
            self.recompute_saved_source_suggestions(row_limit);
            research_row_fit::fit(self, &chrome);
            self.frame_timings
                .note_suggestions(started.elapsed(), false);
            return;
        }
        if matches!(self.omnibar.mode, OmnibarMode::CapturedPages) {
            self.recompute_captured_page_suggestions(row_limit);
            self.frame_timings
                .note_suggestions(started.elapsed(), false);
            return;
        }
        if matches!(self.omnibar.mode, OmnibarMode::PackStatus) {
            self.omnibar.suggestions = self.pack_status_rows(row_limit);
            return self.frame_timings.note_suggestions(started.elapsed(), false);
        }
        if matches!(self.omnibar.mode, OmnibarMode::PlaceStatus) {
            let query = self.omnibar.text.trim().to_lowercase();
            let limit = row_limit.max(1);
            self.omnibar.suggestions = self
                .place
                .status_lines()
                .into_iter()
                .filter(|line| line.to_lowercase().contains(&query))
                .take(if limit > 1 { limit - 1 } else { limit })
                .map(Suggestion::Prompt)
                .collect();
            if self.omnibar.suggestions.is_empty() {
                self.omnibar.suggestions.push(Suggestion::Hint(
                    "No matching place status; clear the filter",
                ));
            }
            if limit > 1 {
                self.omnibar.suggestions.insert(
                    0,
                    Suggestion::Hint("Place status: type to filter; reopen to refresh"),
                );
            }
            self.frame_timings
                .note_suggestions(started.elapsed(), false);
            return;
        }
        let actions = match self.omnibar.command_query().map(str::to_string) {
            Some(query) => self.command_rows(&query, row_limit),
            None => self.available_actions(),
        };
        recompute_suggestions_with_limit(
            &mut self.omnibar,
            &self.graph_runtimes,
            &actions,
            &self.recall,
            row_limit,
        );
        let review_extra = self
            .omnibar
            .suggestions
            .iter()
            .find(|suggestion| crate::chrome_view::is_install_review(suggestion))
            .map(|suggestion| {
                crate::ui::chrome_review_row_extra_height(
                    &crate::chrome_view::row_text(suggestion),
                    &chrome.appearance,
                )
            })
            .unwrap_or(0.0);
        let fitted_limit = crate::ui::visible_row_limit_with_extra_height(
            chrome.omnibar.row_limit,
            &chrome.omnibar.placement,
            self.viewport.1 / chrome.layout_scale(0),
            chrome.appearance.ui_zoom,
            review_extra,
        );
        if fitted_limit < row_limit {
            refit = true;
            recompute_suggestions_with_limit(
                &mut self.omnibar,
                &self.graph_runtimes,
                &actions,
                &self.recall,
                fitted_limit,
            );
        }
        if self.reading.scope.editing_location && self.omnibar.command_query().is_none() {
            let query = self.omnibar.text.trim().to_lowercase();
            if !query.is_empty() {
                let scopes: Vec<_> = self
                    .scope_crumbs()
                    .into_iter()
                    .filter(|crumb| !crumb.current && crumb.label.to_lowercase().contains(&query))
                    .map(|crumb| Suggestion::Act {
                        label: format!("Scope: {}", crumb.label),
                        action: Action::Scope(crate::scope_navigation::ScopeCommand::To(
                            crumb.target,
                        )),
                    })
                    .collect();
                self.omnibar.suggestions.splice(0..0, scopes);
                self.omnibar.suggestions.truncate(fitted_limit.max(1));
            }
        }
        self.frame_timings
            .note_suggestions(started.elapsed(), refit);
    }

    fn recompute_captured_page_suggestions(&mut self, row_limit: usize) {
        self.omnibar.suggestions.clear();
        let row_limit = row_limit.max(1);
        let query = self.omnibar.text.trim();
        let (scope, searchable, hits) = match &self.place {
            crate::place::PlaceState::Offline { snapshot, .. } => {
                let (scope, searchable) = captured_page_scope(snapshot);
                let hits = (searchable && !query.is_empty())
                    .then(|| {
                        snapshot
                            .captured
                            .search(query, row_limit.saturating_sub(1).max(1))
                    })
                    .unwrap_or_default();
                (scope, searchable, hits)
            },
            _ => (
                "Captured pages are unavailable".to_string(),
                false,
                Vec::new(),
            ),
        };
        let show_scope = row_limit > 1 || query.is_empty() || !searchable;
        if show_scope {
            self.omnibar.suggestions.push(Suggestion::Prompt(scope));
        }
        let no_hits = hits.is_empty();
        if query.is_empty() {
            self.omnibar
                .suggestions
                .push(Suggestion::Hint("type to search captured pages"));
        } else if searchable {
            self.omnibar
                .suggestions
                .extend(hits.into_iter().map(|hit| Suggestion::Act {
                    label: format!("Open source: {}", hit.title),
                    action: Action::OpenAddress(hit.source),
                }));
            if no_hits {
                self.omnibar
                    .suggestions
                    .push(Suggestion::Hint("no captured pages match"));
            }
        } else {
            self.omnibar
                .suggestions
                .push(Suggestion::Hint("no captured pages available"));
        }
        self.omnibar.suggestions.truncate(row_limit.max(1));
        self.omnibar.selected = self
            .omnibar
            .suggestions
            .iter()
            .position(|row| matches!(row, Suggestion::Act { .. }))
            .unwrap_or(0);
    }

    pub fn reflow_omnibar(&mut self) {
        if self.omnibar.open {
            self.recompute_omnibar_suggestions();
        }
    }

    pub(super) fn refresh_omnibar(&mut self) -> Vec<Effect> {
        if self.omnibar.open && matches!(self.omnibar.mode, OmnibarMode::SavedSources) {
            let mut effects = if matches!(
                self.research_search.view,
                super::research_search_state::View::Results
            ) {
                self.research_search.page = 0;
                self.research_search.error = None;
                self.issue_research_search()
            } else {
                vec![Effect::Redraw]
            };
            self.recompute_omnibar_suggestions();
            effects.push(Effect::Redraw);
            return effects;
        }
        let asked = self.pending_recall_query();
        self.recompute_omnibar_suggestions();
        match asked {
            Some(query) => vec![Effect::Redraw, Effect::RecallQuery { query }],
            None => vec![Effect::Redraw],
        }
    }

    fn pending_recall_query(&mut self) -> Option<String> {
        let text = self.omnibar.text.trim().to_string();
        let eligible = self.omnibar.open
            && matches!(&self.omnibar.mode, OmnibarMode::Address)
            && self.omnibar.command_query().is_none()
            && text.chars().count() >= MIN_RECALL_CHARS;
        if !eligible {
            self.recall.clear();
            self.recall_query.clear();
            return None;
        }
        if text == self.recall_query {
            return None;
        }
        self.recall_query = text.clone();
        Some(text)
    }

    pub(super) fn open_omnibar(&mut self, command: bool) -> Vec<Effect> {
        self.reading.scope.editing_location = false;
        let command = command || self.session_load_refused();
        let mut effects = self.cancel_smolweb_conversation();
        let target = self.fallback_shell_context();
        self.shell.begin_omnibar(target);
        self.omnibar = OmnibarState {
            open: true,
            text: if command {
                ">".to_string()
            } else {
                String::new()
            },
            ..OmnibarState::default()
        };
        self.omnibar.cursor = self.omnibar.text.len();
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
        self.events.push(AppEvent::OmnibarOpened);
        effects.push(Effect::Redraw);
        effects
    }

    pub(super) fn open_place_status(&mut self) -> Vec<Effect> {
        let mut effects = self.cancel_smolweb_conversation();
        let target = self.fallback_shell_context();
        self.shell.begin_omnibar(target);
        self.recall.clear();
        self.recall_query.clear();
        self.omnibar = OmnibarState {
            open: true,
            mode: OmnibarMode::PlaceStatus,
            ..OmnibarState::default()
        };
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
        if let crate::place::PlaceState::Offline { generation, .. } = self.place {
            effects.push(Effect::ResyncPlace {
                session: self.session_id,
                generation,
            });
        }
        self.events.push(AppEvent::OmnibarOpened);
        effects.push(Effect::Redraw);
        effects
    }

    pub(super) fn open_captured_pages(&mut self) -> Vec<Effect> {
        if !matches!(self.place, crate::place::PlaceState::Offline { .. }) {
            return vec![Effect::Redraw];
        }
        let mut effects = self.cancel_smolweb_conversation();
        let target = self.fallback_shell_context();
        self.shell.begin_omnibar(target);
        self.recall.clear();
        self.recall_query.clear();
        self.omnibar = OmnibarState {
            open: true,
            mode: OmnibarMode::CapturedPages,
            ..OmnibarState::default()
        };
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
        self.events.push(AppEvent::OmnibarOpened);
        effects.push(Effect::Redraw);
        effects
    }

    pub(super) fn close_omnibar(&mut self) -> Vec<Effect> {
        self.reading.scope.editing_location = false;
        let mut effects = self.cancel_smolweb_conversation();
        let focus = self.focus_after_omnibar();
        self.omnibar = OmnibarState::default();
        self.recall.clear();
        self.recall_query.clear();
        self.shell.close_omnibar();
        if self.focus == FocusTarget::Chrome {
            self.focus = focus;
        }
        self.events.push(AppEvent::OmnibarClosed);
        effects.push(Effect::Redraw);
        effects
    }

    pub(crate) fn edit_scope_location(&mut self) -> Vec<Effect> {
        let effects = self.open_omnibar(false);
        self.reading.scope.editing_location = true;
        self.recompute_omnibar_suggestions();
        effects
    }

    pub(super) fn cancel_smolweb_conversation(&mut self) -> Vec<Effect> {
        if matches!(self.omnibar.mode, OmnibarMode::SmolwebSubmissionResult(_)) {
            let effects = self
                .active_smolweb_submission
                .take()
                .filter(|request| self.micron_submission_sources.remove(request).is_some())
                .map(|request| vec![Effect::CancelMicronSubmission { request }])
                .unwrap_or_default();
            return effects;
        }
        let (node, awaiting, reason) = match self.omnibar.mode.clone() {
            OmnibarMode::SmolwebInput(input) => (
                input.node,
                crate::content::NodeContent::AwaitingInput,
                "input cancelled",
            ),
            OmnibarMode::GeminiIdentity(input) => (
                input.node,
                crate::content::NodeContent::AwaitingIdentity,
                "identity creation cancelled",
            ),
            OmnibarMode::GeminiTrust(input) => (
                input.node,
                crate::content::NodeContent::AwaitingTrust,
                "certificate change rejected",
            ),
            _ => return Vec::new(),
        };
        if self.content.get(node) == Some(&awaiting) {
            self.content.note_failed(node, reason.to_string());
            self.events.push(AppEvent::ContentState {
                node,
                state: format!("failed: {reason}"),
            });
            vec![Effect::CloseContent { node }]
        } else {
            Vec::new()
        }
    }

    pub(super) fn omnibar_char(&mut self, c: char) -> Vec<Effect> {
        self.omnibar.insert_str(c.encode_utf8(&mut [0u8; 4]));
        self.omnibar.selected = 0;
        self.refresh_omnibar()
    }

    pub(super) fn omnibar_insert(&mut self, s: String) -> Vec<Effect> {
        self.omnibar.insert_str(&s);
        self.omnibar.selected = 0;
        self.refresh_omnibar()
    }

    pub(super) fn omnibar_backspace(&mut self) -> Vec<Effect> {
        if self.omnibar.backspace() {
            self.omnibar.selected = 0;
            return self.refresh_omnibar();
        }
        vec![Effect::Redraw]
    }

    pub(super) fn omnibar_delete(&mut self) -> Vec<Effect> {
        if self.omnibar.delete_forward() {
            self.omnibar.selected = 0;
            return self.refresh_omnibar();
        }
        vec![Effect::Redraw]
    }

    pub(super) fn omnibar_move(&mut self, delta: i32) -> Vec<Effect> {
        if matches!(self.omnibar.mode, OmnibarMode::SavedSources)
            && !self.research_search.rows.is_empty()
        {
            let len = self.research_search.rows.len() as i32;
            self.research_search.first_row =
                (self.research_search.first_row as i32 + delta).rem_euclid(len) as usize;
            self.recompute_omnibar_suggestions();
            return vec![Effect::Redraw];
        }
        let len = self.omnibar.suggestions.len();
        if len > 0 && self.omnibar_in_command_lane() {
            let menu = &mut self.omnibar.menu;
            menu.selected = Some(self.omnibar.selected);
            menu.step(delta as isize, len);
            self.omnibar.selected = menu.selected.unwrap_or(0);
        } else if len > 0 {
            let cur = self.omnibar.selected as i32;
            self.omnibar.selected = (cur + delta).rem_euclid(len as i32) as usize;
        }
        vec![Effect::Redraw]
    }

    fn omnibar_in_command_lane(&self) -> bool {
        matches!(self.omnibar.mode, OmnibarMode::Address) && self.omnibar.command_query().is_some()
    }

    pub(super) fn show_all_commands(&mut self) -> Vec<Effect> {
        if !self.omnibar.open {
            return vec![Effect::Redraw];
        }
        self.omnibar.menu.expand_all();
        self.omnibar.selected = 0;
        self.recompute_omnibar_suggestions();
        vec![Effect::Redraw]
    }

    pub(super) fn toggle_keep_row(&mut self, index: usize) -> Vec<Effect> {
        match self.omnibar.suggestions.get(index) {
            Some(Suggestion::Act { label, .. }) if self.omnibar.open => {
                let label = label.clone();
                self.toggle_command_kept(&label)
            },
            _ => vec![Effect::Redraw],
        }
    }

    pub(super) fn omnibar_commit_row(&mut self, index: usize) -> Vec<Effect> {
        if !self.omnibar.open || index >= self.omnibar.suggestions.len() {
            return vec![Effect::Redraw];
        }
        self.omnibar.selected = index;
        if self.omnibar_in_command_lane() {
            self.omnibar.menu.selected = Some(index);
        }
        return self.update(Action::OmnibarCommit);
    }

    pub(super) fn repeat_shell_entry(
        &mut self,
        original: crate::shell_services::ShellEntryId,
    ) -> Vec<Effect> {
        let Some((entry, replay)) = self.shell.repeat(original) else {
            return vec![Effect::Redraw];
        };
        let (mut effects, outcome) = match replay.intent {
            ShellIntent::SelectNode { url } => {
                let selected = self.graph_runtimes.select_by_url(&url);
                (
                    vec![Effect::Redraw],
                    ShellOutcome::Completed {
                        summary: if selected {
                            format!("selected {url}")
                        } else {
                            format!("node no longer exists: {url}")
                        },
                    },
                )
            },
            ShellIntent::Navigate { url } => {
                let effects = self.update(Action::OpenAddress(url.clone()));
                (
                    effects,
                    ShellOutcome::Completed {
                        summary: format!("opened {url}"),
                    },
                )
            },
            ShellIntent::Command { label, action } => {
                let effects = self.update(action);
                (
                    effects,
                    ShellOutcome::Completed {
                        summary: format!("ran {label}"),
                    },
                )
            },
        };
        self.shell.complete(entry, outcome);
        effects.push(Effect::Redraw);
        effects
    }

    pub(super) fn open_shell_entry_target(
        &mut self,
        entry: crate::shell_services::ShellEntryId,
    ) -> Vec<Effect> {
        self.shell.request_target(entry);
        vec![Effect::Redraw]
    }
}

#[cfg(test)]
#[path = "omnibar_arms/tests.rs"]
mod tests;
