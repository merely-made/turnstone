// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A Shell's reading of a pane's published search (synthesis plan D56): the
//! offer for the current context, a query against the pane that made it, and
//! the pick of a row. The Omnibar calls these.

use super::*;
use crate::surface_search::{self, SearchOffer};

// Read by the Omnibar once it shows a pane's search; until then only tests call them.
#[allow(dead_code)]
impl Shell {
    /// The search on offer in the current context, if any pane offers one.
    pub(crate) fn surface_search_offer(&self) -> Option<SearchOffer> {
        self.app.search_offer()
    }

    /// Ask the pane that made `offer` for rows matching `text`.
    pub(crate) fn run_surface_search(
        &mut self,
        offer: &SearchOffer,
        text: &str,
        limit: usize,
    ) -> Result<cambium::SurfaceSearchRows, String> {
        let session = self
            .renderers
            .contributed
            .get_mut(offer.source)
            .map(|pane| pane.session_mut());
        let answer = surface_search::run_search(&self.app, session, offer, text, limit);
        self.request_redraw();
        answer
    }

    /// Give the pane that made `offer` the row a person picked.
    pub(crate) fn activate_surface_search_row(
        &mut self,
        offer: &SearchOffer,
        activation: cambium::SurfaceSearchActivation,
    ) -> Result<(), String> {
        let session = self
            .renderers
            .contributed
            .get_mut(offer.source)
            .map(|pane| pane.session_mut());
        let result = surface_search::activate_search_row(&self.app, session, offer, activation);
        self.request_redraw();
        result
    }
}
