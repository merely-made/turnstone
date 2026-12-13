// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A Shell's reading of a pane's published search (synthesis plan D56, D60): a
//! query against the pane that made an offer, and the pick of a row. The
//! Omnibar's pane-search lane asks for them through effects.

use super::*;
use crate::action::Effect;
use crate::surface_search::{self, SearchOffer};

impl Shell {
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

    /// Run the pane-search lane's query or pick, and fold the answer back.
    pub(super) fn effect_pane_search(&mut self, effect: Effect) {
        let effects = match effect {
            Effect::SearchPane {
                ask,
                offer,
                text,
                limit,
            } => {
                let answer = self.run_surface_search(&offer, &text, limit);
                self.app.accept_pane_search_answer(ask, answer)
            },
            Effect::PickPaneRow { offer, activation } => {
                let result = self.activate_surface_search_row(&offer, activation);
                self.app.accept_pane_pick(result)
            },
            _ => return,
        };
        self.run_effects(effects);
    }

    /// Let the open lane follow its pane's offer: called once per wake.
    pub(super) fn resync_pane_search(&mut self) {
        let effects = self.app.pane_search_resync();
        if !effects.is_empty() {
            self.run_effects(effects);
        }
    }
}
