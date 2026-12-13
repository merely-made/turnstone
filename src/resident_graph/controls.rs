// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The controls a resident or invited graph publishes to the panes that
//! follow it (synthesis plan D46): its layout mode, as one choice, and `Fit
//! graph`, as one button after it, then the `kept` group (D58, in
//! `kept_controls`). The Arrange pane shows them; the graph's own bar draws
//! neither. A submission does what the bar's button did, and
//! is refused when the controls it was made against are no longer the ones
//! on offer.

use cambium::{
    STALE_CONTROLS, SurfaceControl, SurfaceControlKind, SurfaceControlOption,
    SurfaceControlSubmission, SurfaceControlValue, SurfaceControls,
};
use mere_view::{DEFAULT_LAYOUT, MereViewEvent, MereViewModel, MereViewRequest, ViewStatus};

use super::{State, kept_controls, worker};

/// The layout choice's id, and its group.
pub(crate) const LAYOUT: &str = "layout";
/// The fit button's id; it sits in the layout group, after the choice.
pub(crate) const FIT: &str = "fit";

/// Whether the bar would have drawn `Fit graph`: the graph is shown and has
/// something to fit.
pub(crate) fn fit_offered(model: &MereViewModel) -> bool {
    !model.hide_graph && !model.graph.nodes.is_empty()
}

/// The controls a graph publishes: the layout choice when it offers layouts,
/// then `Fit graph` when `fit`; none when it offers neither. `epoch` ties the
/// revision to the connection it was read from.
pub(crate) fn graph_controls(
    layouts: &[(String, String)],
    layout: &str,
    epoch: &str,
    fit: bool,
) -> Option<SurfaceControls> {
    if layouts.is_empty() && !fit {
        return None;
    }
    let selected = if layout.is_empty() { DEFAULT_LAYOUT } else { layout };
    let ids: Vec<&str> = layouts.iter().map(|(id, _)| id.as_str()).collect();
    let mut controls = Vec::new();
    if !layouts.is_empty() {
        controls.push(SurfaceControl {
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
        });
    }
    if fit {
        controls.push(SurfaceControl {
            id: FIT.into(),
            label: "Fit graph".into(),
            group: LAYOUT.into(),
            kind: SurfaceControlKind::Action,
        });
    }
    Some(SurfaceControls {
        revision: format!("{epoch}:{selected}:{}:{}", ids.join(","), if fit { FIT } else { "" }),
        controls,
    })
}

/// What an admitted submission asks for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Submitted {
    Layout(String),
    Fit,
}

/// What a submission asks for, when `published` (what the graph would
/// publish now) admits it.
pub(crate) fn submitted(
    published: Option<SurfaceControls>,
    submission: &SurfaceControlSubmission,
) -> Result<Submitted, String> {
    match published
        .ok_or_else(|| STALE_CONTROLS.to_owned())?
        .admit(submission)?
    {
        SurfaceControlValue::Choose(id) if submission.id == LAYOUT => Ok(Submitted::Layout(id)),
        SurfaceControlValue::Press if submission.id == FIT => Ok(Submitted::Fit),
        _ => Err("That control is not offered.".into()),
    }
}

impl State {
    pub(super) fn published_controls(&self) -> Option<SurfaceControls> {
        if self.connection.is_none() || !matches!(self.model.status, ViewStatus::Ready) {
            return None;
        }
        let epoch = self.layout_epoch.to_string();
        let layout = graph_controls(
            &self.layouts,
            &self.model.layout,
            &epoch,
            fit_offered(&self.model),
        );
        Some(kept_controls::with_kept(
            layout,
            &epoch,
            self.kept.keeping(),
            self.kept_address().as_deref(),
        ))
    }

    /// Do what the bar's button did: ask the resident for the layout, or
    /// fit the camera here, in this pane's own view.
    pub(super) fn submit_control(
        &mut self,
        submission: SurfaceControlSubmission,
    ) -> Result<(), String> {
        let published = self.published_controls();
        if let Some(usage) = kept_controls::admitted(published.as_ref(), &submission)? {
            return self.submit_kept(usage);
        }
        match submitted(published, &submission)? {
            Submitted::Fit => {
                self.view.apply_and_lay_out(
                    MereViewEvent::Fit,
                    &self.model,
                    self.size.0,
                    self.size.1,
                );
                Ok(())
            }
            Submitted::Layout(layout) => {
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
    }
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;