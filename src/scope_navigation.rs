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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<Uuid>,
    pub map: Option<PaneId>,
    pub reading: Option<tabard::ReadingAnchor>,
}

pub type Navigation =
    cambium::scope_navigation::ScopeNavigation<ScopePlace<GraphId, Uuid>, ScopeBookmark>;
pub(crate) type Visit = ScopeVisit<ScopePlace<GraphId, Uuid>, ScopeBookmark>;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScopeState {
    pub navigation: Navigation,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub crossings: crate::panes::named::history::Crossings,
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
mod history_menu;

enum CompassStep<'a> {
    Page,
    Reader(ReadTarget),
    Trail(&'a Visit),
    Arrangement(&'a Visit, &'a serde_json::Value),
}

impl ScopeState {
    pub(crate) fn crossing(&self, forward: bool) -> Option<&serde_json::Value> {
        crate::panes::named::history::crossing(&self.navigation, &self.crossings, forward)
    }
}

impl App {
    fn compass_reader(&self) -> Option<ReadTarget> {
        let mut pane = self.active_pane?;
        if self.pane_content(pane) != Some(&PaneContent::Workbench) {
            // Open may leave Arrange (or a follower) focused. Only offer
            // local history for the visible reader that actually publishes
            // the current stop, never for a hidden or unrelated tab.
            let scope = &self.reading.scope;
            if scope.crossing(false).is_none() && scope.crossing(true).is_none() {
                return None;
            }
            pane = scope.reader.filter(|reader| {
                self.primary_publisher() == Some(*reader)
                    && self.frisket.showing(*reader)
                    && self.pane_content(*reader) == Some(&PaneContent::Workbench)
            })?;
        }
        self.focused_read_target()
            .filter(|target| target.pane == pane)
            .or_else(|| {
                self.active_tile(pane)
                    .map(|view| self.read_target(pane, view))
            })
    }

    pub(crate) fn history_command(&mut self, forward: bool) -> Vec<Effect> {
        if self.compass_reader().is_some() || self.reading.scope.crossing(forward).is_some() {
            let direction = if forward {
                ScopeDirection::Forward
            } else {
                ScopeDirection::Back
            };
            self.scope_command(ScopeCommand::Navigate(direction))
        } else if forward {
            self.nav_forward()
        } else {
            self.nav_back()
        }
    }

    pub(crate) fn tab_history_available(&self, forward: bool) -> bool {
        self.compass_reader().is_some()
            && self
                .compass_step(&self.scope_place(), forward, true)
                .is_some()
    }

    pub(crate) fn tab_history(&mut self, forward: bool) -> Vec<Effect> {
        if self.compass_reader().is_none() {
            return vec![Effect::Redraw];
        }
        match self.compass_step(&self.scope_place(), forward, true) {
            Some(CompassStep::Reader(target)) => self.reader_step(target, forward),
            Some(CompassStep::Page) if forward => self.nav_forward(),
            Some(CompassStep::Page) => self.nav_back(),
            _ => vec![Effect::Redraw],
        }
    }

    fn reader_step(&mut self, target: ReadTarget, forward: bool) -> Vec<Effect> {
        self.reading.scope.hint = None;
        let command = if forward {
            cambium::ReadCommand::Forward
        } else {
            cambium::ReadCommand::Back
        };
        self.read_action(crate::reading_view::ReadAction::Command(target, command))
    }

    fn compass_step(
        &self,
        place: &ScopePlace<GraphId, Uuid>,
        forward: bool,
        local_only: bool,
    ) -> Option<CompassStep<'_>> {
        let scope = &self.reading.scope;
        if scope.pending.is_some() {
            return None;
        }
        let session = place.focus.map(|m| self.focused_page_session(m));
        let surface = place.level == ScopeLevel::Document
            && session.is_some_and(|id| self.node_uses_web_surface(id));
        if surface && session.is_some_and(|id| self.content.surface_traversal_pending(id)) {
            return None;
        }
        if !local_only
            && let Some(edge) = scope.crossing(forward)
            && let Some(destination) = scope.navigation.destination(forward)
        {
            // A live link can advance a showing without adding a scope visit.
            // Its newer pages precede the arrangement, not the older ones.
            let newer = surface
                && self.compass_reader().is_some_and(|target| {
                    let side = if forward { "before" } else { "after" };
                    let expected = edge[side]["live_documents"]
                        .get(target.id().to_string())
                        .and_then(|id| id.as_str()?.parse().ok())
                        .unwrap_or(target.member);
                    self.live_document(target) != expected
                });
            if !newer {
                return Some(CompassStep::Arrangement(destination, edge));
            }
        }
        if !surface
            && place.level == ScopeLevel::Document
            && let Some(target) = self.compass_reader()
            && let Some(trail) = self.reading.trails.get(&target)
            && trail.current().is_some_and(|visit| {
                visit.member == target.member
                    && visit.view == target.view
                    && visit.graph == place.graph
            })
            && if forward {
                trail.can_forward()
            } else {
                trail.can_back()
            }
        {
            return Some(CompassStep::Reader(target));
        }
        let page = if forward {
            self.focused_can_forward()
        } else {
            self.focused_can_back()
        };
        if surface && page {
            return Some(CompassStep::Page);
        }
        if local_only {
            return None;
        }
        if let Some(edge) = scope.crossing(forward) {
            return scope
                .navigation
                .destination(forward)
                .map(|v| CompassStep::Arrangement(v, edge));
        }
        scope
            .navigation
            .destination(forward)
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
