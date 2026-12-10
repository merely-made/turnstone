// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The controls a resident or invited graph publishes to the panes that
//! follow it (synthesis plan D46): its layout mode, as one choice. The
//! Arrange pane shows it; the graph's own bar no longer draws a button per
//! layout. A submission does what the bar's button did, and is refused when
//! the controls it was made against are no longer the ones on offer.

use cambium::{
    STALE_CONTROLS, SurfaceControl, SurfaceControlKind, SurfaceControlOption,
    SurfaceControlSubmission, SurfaceControlValue, SurfaceControls,
};
use mere_view::{DEFAULT_LAYOUT, MereViewRequest, ViewStatus};

use super::{State, worker};

/// The layout choice's id, and its group.
pub(crate) const LAYOUT: &str = "layout";

/// The layout choice for the layouts a graph offers, or none when it offers
/// no switch. `epoch` ties the revision to the connection it was read from.
pub(crate) fn layout_controls(
    layouts: &[(String, String)],
    layout: &str,
    epoch: &str,
) -> Option<SurfaceControls> {
    if layouts.is_empty() {
        return None;
    }
    let selected = if layout.is_empty() { DEFAULT_LAYOUT } else { layout };
    let ids: Vec<&str> = layouts.iter().map(|(id, _)| id.as_str()).collect();
    Some(SurfaceControls {
        revision: format!("{epoch}:{selected}:{}", ids.join(",")),
        controls: vec![SurfaceControl {
            id: LAYOUT.into(),
            label: "Layout".into(),
            group: LAYOUT.into(),
            kind: SurfaceControlKind::Choice {
                options: layouts
                    .iter()
                    .map(|(id, label)| SurfaceControlOption {
                        id: id.clone(),
                        label: label.clone(),
                    })
                    .collect(),
                selected: Some(selected.into()),
            },
        }],
    })
}

/// The layout a submission asks for, when `published` (what the graph would
/// publish now) admits it.
pub(crate) fn chosen_layout(
    published: Option<SurfaceControls>,
    submission: &SurfaceControlSubmission,
) -> Result<String, String> {
    match published
        .ok_or_else(|| STALE_CONTROLS.to_owned())?
        .admit(submission)?
    {
        SurfaceControlValue::Choose(id) if submission.id == LAYOUT => Ok(id),
        _ => Err("That control is not offered.".into()),
    }
}

impl State {
    pub(super) fn published_controls(&self) -> Option<SurfaceControls> {
        if self.connection.is_none() || !matches!(self.model.status, ViewStatus::Ready) {
            return None;
        }
        layout_controls(
            &self.layouts,
            &self.model.layout,
            &self.layout_epoch.to_string(),
        )
    }

    /// Ask the resident for the layout, as the bar's button did.
    pub(super) fn submit_control(
        &mut self,
        submission: SurfaceControlSubmission,
    ) -> Result<(), String> {
        let layout = chosen_layout(self.published_controls(), &submission)?;
        if self.send(worker::Request::Graph(MereViewRequest::Layout(layout))) {
            Ok(())
        } else {
            Err(self
                .model
                .notice
                .clone()
                .unwrap_or_else(|| "The resident graph is unavailable.".into()))
        }
    }
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;