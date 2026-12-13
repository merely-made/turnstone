// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The `kept` group a resident graph publishes after its layout group
//! (synthesis plan D58): the keeping switch, `Refresh kept pages` and
//! `Keep this page's text`. The Arrange pane shows them. A submission sends
//! the worker request the panel's buttons used to send, and is refused when
//! the controls it was made against are no longer the ones on offer.

use cambium::{
    STALE_CONTROLS, SurfaceControl, SurfaceControlKind, SurfaceControlSubmission,
    SurfaceControlValue, SurfaceControls,
};
use chirograph::{PortableCardV1, RetainedKeeping};

use super::{State, kept, worker};

/// The group's name, and the ids of its controls.
pub(crate) const KEPT: &str = "kept";
pub(crate) const KEEP: &str = "keep";
pub(crate) const REFRESH: &str = "kept-refresh";
pub(crate) const KEEP_PAGE: &str = "keep-page";

/// The focused node's address: its card's `Address` row, which is also where
/// `Open address` reads it. None when the card has no such row or it is
/// blank.
pub(super) fn address_of(card: Option<&PortableCardV1>) -> Option<String> {
    let value = card?
        .values
        .iter()
        .find(|value| value.label == "Address")?
        .value
        .trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn keeping_tag(keeping: Option<&RetainedKeeping>) -> &'static str {
    match keeping {
        Some(RetainedKeeping::On) => "on",
        Some(RetainedKeeping::Off) => "off",
        Some(RetainedKeeping::Paused { .. }) => "paused",
        None => "unavailable",
    }
}

fn control(id: &str, label: &str, kind: SurfaceControlKind) -> SurfaceControl {
    SurfaceControl {
        id: id.into(),
        label: label.into(),
        group: KEPT.into(),
        kind,
    }
}

/// `layout` (the layout group, when there is one) followed by the kept group.
/// `epoch` stands in for the layout group's revision when there is none. The
/// revision changes with the keeping state and, while a page can be kept,
/// with the focused address, so a press made for another page is refused.
pub(crate) fn with_kept(
    layout: Option<SurfaceControls>,
    epoch: &str,
    keeping: Option<&RetainedKeeping>,
    address: Option<&str>,
) -> SurfaceControls {
    let (base, mut controls) = layout.map_or_else(
        || (epoch.to_owned(), Vec::new()),
        |layout| (layout.revision, layout.controls),
    );
    let on = matches!(keeping, Some(RetainedKeeping::On));
    if matches!(keeping, Some(RetainedKeeping::On | RetainedKeeping::Off)) {
        controls.push(control(
            KEEP,
            "Keep page text",
            SurfaceControlKind::Toggle { on },
        ));
    }
    controls.push(control(
        REFRESH,
        "Refresh kept pages",
        SurfaceControlKind::Action,
    ));
    let page = address.filter(|_| on);
    if page.is_some() {
        controls.push(control(
            KEEP_PAGE,
            "Keep this page's text",
            SurfaceControlKind::Action,
        ));
    }
    SurfaceControls {
        revision: format!("{base}|{}|{}", keeping_tag(keeping), page.unwrap_or("")),
        controls,
    }
}

/// What an admitted submission to the kept group asks for.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Use {
    Keep(bool),
    Refresh,
    KeepPage,
}

/// What a submission asks for when it names a kept control and `published`
/// admits it; `Ok(None)` when it names another group's control.
pub(super) fn admitted(
    published: Option<&SurfaceControls>,
    submission: &SurfaceControlSubmission,
) -> Result<Option<Use>, String> {
    let id = submission.id.as_str();
    if ![KEEP, REFRESH, KEEP_PAGE].contains(&id) {
        return Ok(None);
    }
    match (id, published.ok_or(STALE_CONTROLS)?.admit(submission)?) {
        (KEEP, SurfaceControlValue::Set(on)) => Ok(Some(Use::Keep(on))),
        (REFRESH, SurfaceControlValue::Press) => Ok(Some(Use::Refresh)),
        (KEEP_PAGE, SurfaceControlValue::Press) => Ok(Some(Use::KeepPage)),
        _ => Err("That control is not offered.".into()),
    }
}

impl State {
    /// The focused node's address, when it has one.
    pub(super) fn kept_address(&self) -> Option<String> {
        address_of(self.record.as_ref())
    }

    /// Send the request the panel's matching button sent.
    pub(super) fn submit_kept(&mut self, usage: Use) -> Result<(), String> {
        let request = match usage {
            Use::Keep(on) => kept::Request::SetKeep(on),
            Use::Refresh => kept::Request::Refresh,
            Use::KeepPage => {
                kept::Request::Capture(self.kept_address().ok_or("That control is not offered.")?)
            },
        };
        if self.send(worker::Request::Kept(request)) {
            Ok(())
        } else {
            Err(self
                .model
                .notice
                .clone()
                .unwrap_or_else(|| "The resident graph is unavailable.".into()))
        }
    }

    /// Ask for the keeping state once per scope, so the controls above can
    /// say what is on offer before the Kept pages panel is ever opened.
    pub(super) fn read_keeping(&mut self) {
        if !self.kept.read_asked
            && matches!(self.model.status, mere_view::ViewStatus::Ready)
            && self.requested == self.completed
            && self.send(worker::Request::Kept(kept::Request::Read))
        {
            self.kept.read_asked = true;
        }
    }
}

#[cfg(test)]
#[path = "kept_controls_tests.rs"]
mod tests;
