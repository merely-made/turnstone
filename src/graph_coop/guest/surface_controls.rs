// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The controls an invited graph publishes (synthesis plan D46): the layout
//! choice and `Fit graph`. Both act on the guest's own view only.

use std::collections::HashMap;

use chirograph::PortableCardV1;
use mere_view::{MereViewEvent, MereViewModel, MereViewRequest};

use super::{State, worker};
use crate::resident_graph::{Submitted, fit_offered, graph_controls, submitted};

/// The drawn model, the layouts it offered (published, not drawn), and the
/// cards. The bar draws neither the layouts nor `Fit graph`.
pub(super) fn reading(
    data: &graphshell_host::coop::Data,
) -> (MereViewModel, Vec<(String, String)>, HashMap<String, PortableCardV1>) {
    let (mut model, cards) = worker::guest_reading(data);
    let layouts = std::mem::take(&mut model.layouts);
    model.hide_fit = true;
    (model, layouts, cards)
}

impl State {
    pub(super) fn published_controls(&self) -> Option<cambium::SurfaceControls> {
        self.panel.as_ref()?.update.data.as_ref()?;
        graph_controls(&self.layouts, &self.model.layout, "guest", fit_offered(&self.model))
    }

    pub(super) fn submit_control(
        &mut self,
        submission: cambium::SurfaceControlSubmission,
    ) -> Result<(), String> {
        match submitted(self.published_controls(), &submission)? {
            Submitted::Layout(layout) => self.request(MereViewRequest::Layout(layout)),
            Submitted::Fit => self.view.apply_and_lay_out(
                MereViewEvent::Fit,
                &self.model,
                self.size.0,
                self.size.1,
            ),
        }
        Ok(())
    }
}
