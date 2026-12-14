// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Scope routes are view intent. Reading, graph truth and pane arrangement keep
//! their owners; history records accepted projections, never synthetic parents.
use crate::{
    action::{Action, Effect},
    app::App,
    panes::{GraphId, PaneContent, PaneId},
    reading_view::ReadTarget,
};
use cambium::scope_navigation::{
    HistoryTarget, NodeActivation, ScopeCamera, ScopeControls, ScopeDirection, ScopeVisit,
};
pub use incipit::navigation::browser::{ScopeContext, ScopeDestination, ScopeLevel, ScopePlace};
pub type Destination = ScopeDestination<GraphId, Uuid>;
pub type ScopeCommand = cambium::scope_navigation::ScopeCommand<Destination>;
pub type ScopeCrumb = cambium::scope_navigation::ScopeCrumb<Destination>;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeBookmark {
    pub reader: Option<PaneId>,
    pub map: Option<PaneId>,
    pub reading: Option<tabard::ReadingAnchor>,
}

pub type Navigation =
    cambium::scope_navigation::ScopeNavigation<ScopePlace<GraphId, Uuid>, ScopeBookmark>;
type Visit = cambium::scope_navigation::ScopeVisit<ScopePlace<GraphId, Uuid>, ScopeBookmark>;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScopeState {
    pub navigation: Navigation,
    pub reader: Option<PaneId>,
    #[serde(skip)]
    pub hint: Option<ScopeDirection>,
    #[serde(skip)]
    pub restoring: bool,
    #[serde(skip)]
    pub pending: Option<(Visit, Option<bool>)>,
    #[serde(skip)]
    pub activation: std::collections::BTreeMap<PaneId, NodeActivation<(Uuid, Uuid)>>,
    #[serde(skip)]
    pub read_request: Option<(GraphId, Uuid, Uuid)>,
    #[serde(skip)]
    pub editing_location: bool,
}

#[cfg(test)]
mod tests;

mod presentation;

enum CompassStep<'a> {
    Page,
    Trail(&'a Visit),
}

impl App {
    /// Shared by the compass snapshot and activation. A pending traversal
    /// temporarily disables both directions; it isn't the end of the stack.
    fn compass_step(
        &self,
        place: &ScopePlace<GraphId, Uuid>,
        forward: bool,
    ) -> Option<CompassStep<'_>> {
        let scope = &self.reading.scope;
        if scope.pending.is_some() {
            return None;
        }
        let surface = place.level == ScopeLevel::Document
            && place.focus.is_some_and(|m| self.node_uses_web_surface(m));
        if surface && place.focus.is_some_and(|m| self.content.surface_traversal_pending(m)) {
            return None;
        }
        let page = if forward {
            self.focused_can_forward()
        } else {
            self.focused_can_back()
        };
        if surface && page {
            return Some(CompassStep::Page);
        }
        scope.navigation.destination(forward)
            .map(CompassStep::Trail)
            .or_else(|| page.then_some(CompassStep::Page))
    }
}

#[path = "scope_navigation/app_apply_scope_visit.rs"]
mod app_apply_scope_visit;
#[path = "scope_navigation/app_scope_place.rs"]
mod app_scope_place;
#[path = "scope_navigation/scope_bookmark_validate.rs"]
mod scope_bookmark_validate;
