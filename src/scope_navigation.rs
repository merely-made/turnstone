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
type Visit = ScopeVisit<ScopePlace<GraphId, Uuid>, ScopeBookmark>;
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
    Reader(ReadTarget),
    Trail(&'a Visit),
}

impl App {
    fn compass_reader(&self) -> Option<ReadTarget> {
        let pane = self.active_pane?;
        if self.pane_content(pane) != Some(&PaneContent::Workbench) {
            return None;
        }
        self.focused_read_target()
            .filter(|target| target.pane == pane)
            .or_else(|| {
                self.active_tile(pane)
                    .map(|view| self.read_target(pane, view))
            })
    }

    pub(crate) fn history_command(&mut self, forward: bool) -> Vec<Effect> {
        if self.compass_reader().is_some() {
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

    fn compass_step(
        &self,
        place: &ScopePlace<GraphId, Uuid>,
        forward: bool,
    ) -> Option<CompassStep<'_>> {
        let scope = &self.reading.scope;
        if scope.pending.is_some() {
            return None;
        }
        let session = place.focus.map(|m| self.focused_surface_session(m));
        let surface = place.level == ScopeLevel::Document
            && session.is_some_and(|id| self.node_uses_web_surface(id));
        if surface && session.is_some_and(|id| self.content.surface_traversal_pending(id)) {
            return None;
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
