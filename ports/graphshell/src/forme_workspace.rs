use kernel::graph::Graph;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

pub mod named;

pub type FormeWorkspace = platen::workspace::FormeWorkspace<GraphshellFormePreferences>;
pub type GraphshellFormeSession = platen::workspace::FormeSession<GraphshellFormePreferences>;
pub type GraphshellSaveKind = platen::workspace::SaveKind<GraphshellFormePreferences>;
pub type GraphshellPreparedSave = platen::workspace::PreparedSave<GraphshellFormePreferences>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphshellFormePreferences {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub workspaces: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub named_layouts: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub arrangement_crossings: BTreeMap<usize, serde_json::Value>,
    #[serde(default)]
    pub inspector_source: crate::pane_source::InspectorSource,
    #[serde(default)]
    pub focused_reading: Option<Uuid>,
    #[serde(default)]
    pub reading_preferences: tabard::ReadingProjections<Uuid>,
    #[serde(default)]
    pub reading_anchors: BTreeMap<Uuid, tabard::ReadingAnchor>,
    /// Access -> (document, requested percent). Never save a session handle.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub page_zooms: BTreeMap<Uuid, (Uuid, u16)>,
    #[serde(default)]
    pub reading_trail: tabard::ReadingTrail<Uuid>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reading_trails: BTreeMap<Uuid, tabard::ReadingTrail<Uuid>>,
    #[serde(default)]
    pub scope_navigation: crate::scope_policy::ScopeNavigation<tabard::ReadingAnchor>,
}
impl GraphshellFormePreferences {
    pub fn trail_for_view(&self, view: Uuid) -> Option<&tabard::ReadingTrail<Uuid>> {
        if self.focused_reading == Some(view) {
            Some(&self.reading_trail)
        } else {
            self.reading_trails.get(&view)
        }
    }
}

impl platen::workspace::WorkspacePreferences for GraphshellFormePreferences {
    fn focused_reading(&self) -> Option<Uuid> {
        self.focused_reading
    }
    fn set_focused_reading(&mut self, member: Option<Uuid>) {
        if self.focused_reading == member {
            return;
        }
        if let Some(previous) = self.focused_reading {
            if let Some(anchor) = self.reading_anchors.get(&previous) {
                self.reading_trail.anchor_current(anchor.clone());
            }
            self.reading_trails
                .insert(previous, self.reading_trail.clone());
        }
        if let Some(view) = member
            && let Some(saved) = self.reading_trails.remove(&view)
        {
            self.reading_trail = saved;
        }
        self.focused_reading = member;
    }
    fn duplicated_view(&mut self, source: Uuid, duplicate: Uuid) {
        self.reading_preferences
            .set(duplicate, self.reading_preferences.get(&source));
        if let Some(zoom) = self.page_zooms.get(&source).copied() {
            self.page_zooms.insert(duplicate, zoom);
        }
        let mut trail = self.trail_for_view(source).cloned().unwrap_or_default();
        if !trail.replace_current(duplicate) {
            trail.visit(duplicate);
        }
        if let Some(anchor) = self
            .reading_anchors
            .get(&source)
            .or_else(|| trail.current_anchor())
            .cloned()
        {
            self.reading_anchors.insert(duplicate, anchor.clone());
            trail.anchor_current(anchor);
        }
        if let Some(mut visit) = self.scope_navigation.current().cloned()
            && visit.place.level == crate::scope_policy::ScopeLevel::Document
            && visit.place.focus == Some(source)
        {
            visit.place.focus = Some(duplicate);
            visit.anchor = trail.current_anchor().cloned();
            self.scope_navigation.capture(visit);
        }
        self.reading_trails.insert(duplicate, trail);
    }
    fn visit_reading(&mut self, member: Uuid) {
        self.reading_trail.visit(member);
    }
    fn reading_after_close(&self, members: &[Uuid], stack: &[Uuid], closed: Uuid) -> Option<Uuid> {
        cambium::scope_navigation::reading_after_close_in_stack(
            members,
            stack,
            self.focused_reading.as_ref(),
            &closed,
        )
    }
    fn validate(&self, graph_id: Uuid, members: &[Uuid]) -> Result<(), String> {
        self.validate_with_limits(graph_id, members, platen::FormeLimits::default())
    }
    fn validate_with_limits(
        &self,
        graph_id: Uuid,
        members: &[Uuid],
        limits: platen::FormeLimits,
    ) -> Result<(), String> {
        self.reading_trail.validate()?;
        if self.reading_trails.len() > limits.remembered_ids {
            return Err("Too many reading histories".into());
        }
        for (view, trail) in &self.reading_trails {
            if !members.contains(view) {
                return Err("Reading history has no projection".into());
            }
            trail.validate()?;
        }
        self.scope_navigation.validate(
            |place| {
                place.valid()
                    && place.graph == graph_id
                    && place.parents().iter().all(|p| p.graph == graph_id)
            },
            |anchor| anchor.validate().is_ok(),
        )?;
        if self.reading_anchors.len() > limits.remembered_ids {
            return Err("Too many reading anchors".into());
        }
        for (access, anchor) in &self.reading_anchors {
            if !members.contains(access) {
                return Err("Reading anchor has no projection".into());
            }
            anchor.validate()?;
        }
        if self.page_zooms.len() > limits.remembered_ids
            || self.page_zooms.iter().any(|(id, (document, percent))| {
                !members.contains(id) || document.is_nil() || *percent == 0
            })
        {
            return Err("Invalid reading zoom".into());
        }
        self.reading_preferences.validate()?;
        if self
            .reading_preferences
            .keys()
            .any(|access| !members.contains(access))
        {
            return Err("Reading preferences have no projection".into());
        }
        Ok(())
    }
}

pub fn slot(graph: Uuid) -> String {
    format!("graphshell.forme-workspace/v1/{graph}")
}

pub(crate) fn canvas_region(
    region: Option<platen::workspace::WorkspaceRegion>,
) -> Option<cartography::canvas::FormeRegion> {
    region.map(|region| cartography::canvas::FormeRegion {
        id: region.id,
        bounds: region.bounds,
        cells: region
            .cells
            .into_iter()
            .map(|cell| cartography::canvas::FormeCell {
                member: cell.member,
                bounds: cell.bounds,
            })
            .collect(),
        locked: region.locked,
        visible: region.visible,
    })
}

pub fn project_region(
    workspace: &FormeWorkspace,
    owner: Uuid,
    graph: &Graph,
) -> Result<Option<cartography::canvas::FormeRegion>, String> {
    workspace.project_region(owner, graph).map(canvas_region)
}

#[cfg(test)]
#[path = "forme_workspace/views_tests.rs"]
mod views_tests;

#[cfg(test)]
#[path = "forme_session_lifecycle_tests.rs"]
mod lifecycle_tests;
