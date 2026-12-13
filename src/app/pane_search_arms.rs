// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A pane's published search as its own Omnibar lane (synthesis plan D60).
//!
//! `Search kept pages` (or whatever the pane words it as) opens a lane that
//! holds only that pane's hits, the way Captured pages and Saved sources work.
//! The pane's session lives in the shell, so a query leaves the app as an
//! [`Effect::SearchPane`] and its answer comes back through
//! [`App::accept_pane_search_answer`]; a pick travels the same way. The lane is
//! for any pane's search: it knows rows by id, title and detail only.

use cambium::{STALE_SEARCH, SurfaceSearchActivation, SurfaceSearchRows};

use super::App;
use crate::action::{Action, Effect};
use crate::observe::AppEvent;
use crate::surface::FocusTarget;
use crate::surface_search::{SearchOffer, status_line};
use crate::ui::{OmnibarMode, OmnibarState, Suggestion};

/// What the lane says once the pane it searches is gone.
pub(crate) const PANE_CLOSED: &str = "The pane closed.";

#[derive(Default)]
pub(crate) struct PaneSearchState {
    /// The offer the lane was opened for, or the one it adopted since.
    pub offer: Option<SearchOffer>,
    /// The last answer: rows with their revision and summary, or a refusal.
    pub answer: Option<Result<SurfaceSearchRows, String>>,
    /// A refusal of a pick, shown in place of the summary until the next
    /// answer.
    pub notice: Option<String>,
    /// The pane is gone: the lane stays open, saying so, until closed.
    pub closed: bool,
    /// The number of the last query sent; an answer for another is dropped.
    pub asked: u64,
    /// The most rows a query asks for, as the last recount left room.
    pub limit: usize,
}

impl PaneSearchState {
    /// Drop what the pane answered, keeping the offer the lane is for.
    pub(crate) fn forget_answer(&mut self) {
        self.answer = None;
        self.notice = None;
    }

    fn rows(&self) -> Option<&SurfaceSearchRows> {
        if self.closed {
            return None;
        }
        self.answer.as_ref()?.as_ref().ok()
    }

    /// The lane's one non-committable line: why the pane is gone, a refused
    /// pick, the answer's summary or its refusal.
    fn status(&self) -> Option<String> {
        let line = if self.closed {
            PANE_CLOSED.to_string()
        } else if let Some(notice) = &self.notice {
            notice.clone()
        } else {
            self.answer.as_ref().map(status_line)?
        };
        (!line.is_empty()).then_some(line)
    }
}

impl App {
    fn pane_search_lane_open(&self) -> bool {
        self.omnibar.open && matches!(self.omnibar.mode, OmnibarMode::PaneSearch)
    }

    /// The palette row for the search on offer, worded by the pane that offers
    /// it. Not a Rail entry and without a chord.
    pub(crate) fn pane_search_row(&self) -> Option<(String, Action)> {
        let offer = self.search_offer()?;
        Some((offer.search.prompt, Action::SearchPane))
    }

    pub(super) fn open_pane_search(&mut self) -> Vec<Effect> {
        let Some(offer) = self.search_offer() else {
            return vec![Effect::Redraw];
        };
        let target = self.fallback_shell_context();
        self.shell.begin_omnibar(target);
        self.recall.clear();
        self.recall_query.clear();
        self.omnibar = OmnibarState {
            open: true,
            mode: OmnibarMode::PaneSearch,
            ..OmnibarState::default()
        };
        self.pane_search = PaneSearchState {
            offer: Some(offer),
            ..PaneSearchState::default()
        };
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
        self.events.push(AppEvent::OmnibarOpened);
        // The empty query: the pane re-reads its pages on it.
        let mut effects = self.ask_pane_search();
        effects.push(Effect::Redraw);
        effects
    }

    /// Send the lane's text as a query for the lane's offer.
    fn ask_pane_search(&mut self) -> Vec<Effect> {
        let Some(offer) = self.pane_search.offer.clone() else {
            return Vec::new();
        };
        if self.pane_search.closed {
            return Vec::new();
        }
        self.pane_search.asked += 1;
        vec![Effect::SearchPane {
            ask: self.pane_search.asked,
            offer,
            text: self.omnibar.text.trim().to_string(),
            limit: self.pane_search.limit.max(1),
        }]
    }

    /// The text changed: rows already shown stay until the pane answers.
    pub(super) fn refresh_pane_search(&mut self) -> Vec<Effect> {
        self.recompute_omnibar_suggestions();
        let mut effects = self.ask_pane_search();
        effects.push(Effect::Redraw);
        effects
    }

    pub(super) fn recompute_pane_search_suggestions(&mut self, row_limit: usize) {
        let row_limit = row_limit.max(1);
        // Leave room for the status line above the rows.
        self.pane_search.limit = row_limit.saturating_sub(1).max(1);
        let rows: Vec<Suggestion> = self
            .pane_search
            .rows()
            .map(|answer| {
                answer
                    .rows
                    .iter()
                    .map(|row| Suggestion::PaneRow {
                        id: row.id.clone(),
                        title: row.title.clone(),
                        detail: row.detail.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        // With nothing to say the lane names its material instead.
        let line = self.pane_search.status().or_else(|| {
            self.pane_search
                .offer
                .as_ref()
                .map(|offer| offer.search.label.clone())
        });
        let mut shown = Vec::new();
        // A one-row setting still offers a result before the line.
        if let Some(line) = line
            && (row_limit > 1 || rows.is_empty())
        {
            shown.push(Suggestion::Prompt(line));
        }
        shown.extend(rows);
        shown.truncate(row_limit);
        self.omnibar.suggestions = shown;
        self.omnibar.selected = self
            .omnibar
            .suggestions
            .iter()
            .position(|row| matches!(row, Suggestion::PaneRow { .. }))
            .unwrap_or(0);
    }

    /// Enter or a click: send the pick for the rows the lane shows. The lane
    /// closes when the pane accepts it, not before.
    pub(super) fn commit_pane_search(&mut self) -> Vec<Effect> {
        let Some(Suggestion::PaneRow { id, .. }) = self.omnibar.selection().cloned() else {
            return vec![Effect::Redraw];
        };
        let state = &self.pane_search;
        let (Some(offer), Some(Ok(rows)), false) = (&state.offer, &state.answer, state.closed)
        else {
            return vec![Effect::Redraw];
        };
        vec![
            Effect::PickPaneRow {
                offer: offer.clone(),
                activation: SurfaceSearchActivation {
                    revision: rows.revision.clone(),
                    id,
                },
            },
            Effect::Redraw,
        ]
    }

    /// The pane's answer to query number `ask`.
    pub fn accept_pane_search_answer(
        &mut self,
        ask: u64,
        answer: Result<SurfaceSearchRows, String>,
    ) -> Vec<Effect> {
        if !self.pane_search_lane_open() || self.pane_search.closed || ask != self.pane_search.asked
        {
            return vec![Effect::Redraw];
        }
        let stale = matches!(&answer, Err(reason) if reason == STALE_SEARCH);
        self.pane_search.answer = Some(answer);
        self.pane_search.notice = None;
        self.recompute_omnibar_suggestions();
        let mut effects = vec![Effect::Redraw];
        if stale {
            effects.extend(self.pane_search_resync());
        }
        effects
    }

    /// The pane's verdict on a pick: accepted closes the lane; a refusal stays
    /// in it as its status line.
    pub fn accept_pane_pick(&mut self, result: Result<(), String>) -> Vec<Effect> {
        if !self.pane_search_lane_open() {
            return vec![Effect::Redraw];
        }
        match result {
            Ok(()) => self.close_omnibar(),
            Err(reason) => {
                let stale = reason == STALE_SEARCH;
                self.pane_search.notice = Some(reason);
                self.recompute_omnibar_suggestions();
                let mut effects = vec![Effect::Redraw];
                if stale {
                    effects.extend(self.pane_search_resync());
                }
                effects
            },
        }
    }

    /// Follow the offer of the lane's requester. A new revision (the pane
    /// re-read its pages) is adopted and asked again with the same text; no
    /// offer at all means the pane closed, and the lane says so and stays
    /// open until the person closes it. Cheap when nothing changed.
    pub fn pane_search_resync(&mut self) -> Vec<Effect> {
        if !self.pane_search_lane_open() || self.pane_search.closed {
            return Vec::new();
        }
        let Some(held) = self.pane_search.offer.clone() else {
            return Vec::new();
        };
        match self.offer_for(held.requester) {
            Some(current) if current == held => Vec::new(),
            Some(current) => {
                self.pane_search.offer = Some(current);
                let mut effects = self.ask_pane_search();
                effects.push(Effect::Redraw);
                effects
            },
            None => {
                self.pane_search.closed = true;
                self.pane_search.forget_answer();
                self.recompute_omnibar_suggestions();
                vec![Effect::Redraw]
            },
        }
    }
}

#[cfg(test)]
#[path = "pane_search_tests.rs"]
mod tests;
