// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A pane's published search, read by the app (synthesis plan D56).
//!
//! The Omnibar is the first reader: it asks for the offer in the current
//! context, runs a query against the pane that made it, shows the rows and
//! summary or the refusal, and hands back the row a person picks. A query or a
//! pick is made for one offer: it is refused, with the contract's wording,
//! when the pane followed, or the offer the pane made, has since changed. The
//! pane itself admits again against what it would publish now.

use cambium::{
    RetainedSurfaceSession, STALE_SEARCH, SurfaceSearch, SurfaceSearchActivation,
    SurfaceSearchQuery, SurfaceSearchRows,
};

use crate::app::App;
use crate::panes::PaneId;

/// A search on offer, with who offered it and to whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchOffer {
    /// The pane the person is in, the one that follows or is the source.
    pub requester: PaneId,
    /// The pane that publishes the search and answers it.
    pub source: PaneId,
    pub admission: uuid::Uuid,
    pub search: SurfaceSearch,
}

impl App {
    /// The search on offer in the current context: the active pane's own, or
    /// the one it follows.
    pub(crate) fn search_offer(&self) -> Option<SearchOffer> {
        self.offer_for(self.active_pane?)
    }

    /// The search `requester` is offered now: its own, or the one it follows.
    pub(crate) fn offer_for(&self, requester: PaneId) -> Option<SearchOffer> {
        let (source, admission, search) = self.followed_search(requester)?;
        Some(SearchOffer {
            requester,
            source,
            admission,
            search: search.clone(),
        })
    }

    /// Whether `offer` is still what the app would offer for its requester.
    fn search_offer_current(&self, offer: &SearchOffer) -> bool {
        self.followed_search(offer.requester)
            .is_some_and(|(source, admission, search)| {
                source == offer.source
                    && admission == offer.admission
                    && search.revision == offer.search.revision
            })
    }
}

fn current(app: &App, offer: &SearchOffer) -> Result<(), String> {
    if app.search_offer_current(offer) {
        Ok(())
    } else {
        Err(STALE_SEARCH.into())
    }
}

/// Ask the source of `offer` (its session, `None` when the pane has closed)
/// for the rows matching `text`, at most `limit`.
pub(crate) fn run_search(
    app: &App,
    session: Option<&mut dyn RetainedSurfaceSession>,
    offer: &SearchOffer,
    text: &str,
    limit: usize,
) -> Result<SurfaceSearchRows, String> {
    current(app, offer)?;
    session
        .ok_or_else(|| "The pane closed.".to_string())?
        .search(SurfaceSearchQuery {
            revision: offer.search.revision.clone(),
            text: text.to_owned(),
            limit,
        })
}

/// Give the source of `offer` the row a person picked from its answer.
pub(crate) fn activate_search_row(
    app: &App,
    session: Option<&mut dyn RetainedSurfaceSession>,
    offer: &SearchOffer,
    activation: SurfaceSearchActivation,
) -> Result<(), String> {
    current(app, offer)?;
    session
        .ok_or_else(|| "The pane closed.".to_string())?
        .activate_search_row(activation)
}

/// The one line to show for an answer: its summary, or why there is none.
pub(crate) fn status_line(answer: &Result<SurfaceSearchRows, String>) -> String {
    match answer {
        Ok(rows) => rows.summary.clone(),
        Err(reason) => reason.clone(),
    }
}

#[cfg(test)]
#[path = "surface_search_tests.rs"]
mod tests;
