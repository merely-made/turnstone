use crate::{
    action::{Action, Effect},
    app::App,
    panes::PaneId,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ReadTarget {
    pub pane: PaneId,
    pub member: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<Uuid>,
    #[serde(default)]
    pub detached: bool,
}
#[cfg(test)]
mod tests;
pub(crate) mod source;
mod views;

impl ReadTarget {
    pub(crate) fn primary(pane: PaneId, member: Uuid) -> Self {
        Self {
            pane,
            member,
            view: None,
            detached: false,
        }
    }

    pub(crate) fn id(self) -> Uuid {
        self.view.unwrap_or(self.member)
    }

    pub(crate) fn appearance(self, window: u64) -> crate::surface::SurfaceId {
        let role = if self.detached {
            0x1000_0000_0000_0000 | self.pane.0
        } else {
            crate::surface::appearance::workbench_appearance_role(self.pane, self.id())
        };
        crate::surface::SurfaceId::content_appearance(
            self.member,
            role ^ window.wrapping_mul(0x9e37_79b9_7f4a_7c15),
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum ReadAction {
    Close(ReadTarget),
    Command(ReadTarget, cambium::ReadCommand),
    Query(ReadTarget, cambium::TextInput),
}
pub type FindUi = cambium::ReadFind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingProgress {
    pub furthest: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_y: Option<f32>,
}

#[derive(Default)]
pub struct ReadingState {
    pub(crate) pages: crate::content::live_views::Lineages,
    pub(crate) sources: BTreeSet<Uuid>,
    pub cards: cambium::FocusCardDeck<crate::focus_card::Target>,
    pub(crate) connection: crate::connection_answer::State,
    preferences: tabard::ReadingProjections<ReadTarget>,
    pub find: BTreeMap<ReadTarget, FindUi>,
    pub anchors: BTreeMap<ReadTarget, tabard::ReadingAnchor>,
    pub progress: BTreeMap<ReadTarget, ReadingProgress>,
    pub(crate) pending_scroll_restore: BTreeMap<Uuid, f32>,
    pub trails: BTreeMap<ReadTarget, tabard::ReadingTrail<ReadVisit>>,
    pub(crate) active: BTreeMap<PaneId, ReadTarget>,
    last_reader: std::collections::HashMap<crate::panes::GraphId, PaneId>,
    pub(crate) workbench_error: Option<String>,
    pub(crate) named: crate::panes::named::native::Personal,
    pub(crate) workbench_notice: Option<String>,
    pub excerpts: BTreeMap<Uuid, String>,
    pub scope: crate::scope_navigation::ScopeState,
    pub load_error: Option<String>,
    pub(crate) limits: platen::FormeLimits,
    pub(crate) closed: std::collections::VecDeque<ClosedReading>,
}

pub(crate) struct ClosedReading {
    pub target: ReadTarget,
    pub forme: crate::app::FormeRuntimeKey,
    pub neighbors: Vec<Uuid>,
    pub anchor: Option<tabard::ReadingAnchor>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadVisit {
    pub graph: crate::panes::GraphId,
    pub member: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<Uuid>,
}
#[derive(Serialize, Deserialize)]
struct SavedReading {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pages: BTreeMap<Uuid, crate::content::live_views::SavedPage>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    sources: BTreeSet<Uuid>,
    choices: Vec<Choice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    trails: Vec<(PaneId, tabard::ReadingTrail<ReadVisit>)>,
    #[serde(default)]
    scope: crate::scope_navigation::ScopeState,
}
#[derive(Serialize, Deserialize)]
struct Choice {
    target: ReadTarget,
    preferences: tabard::ReadingPreferences,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trail: Option<tabard::ReadingTrail<ReadVisit>>,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    anchor: Option<tabard::ReadingAnchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    progress: Option<ReadingProgress>,
}
fn bare_anchor(saved: &serde_json::Value) -> bool {
    fn visit(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(fields) => {
                fields
                    .get("anchor")
                    .is_some_and(|anchor| anchor.get("source").is_some())
                    || fields.values().any(visit)
            },
            serde_json::Value::Array(items) => items.iter().any(visit),
            _ => false,
        }
    }
    saved.get("scope").is_some_and(visit)
}
impl ReadingState {
    pub fn preferences(&self, target: ReadTarget) -> tabard::ReadingPreferences {
        self.preferences.get(&target)
    }
    pub(crate) fn for_surface(
        &self,
        surface: crate::surface::Surface,
        window: u64,
    ) -> tabard::ReadingPreferences {
        self.preferences
            .iter()
            .find_map(|(target, value)| (target.appearance(window) == surface.id).then_some(*value))
            .unwrap_or_default()
    }
    #[cfg(test)]
    pub fn load(root: &Path) -> Self {
        Self::load_with_limits(root, Default::default())
    }

    pub(crate) fn load_with_limits(root: &Path, limits: platen::FormeLimits) -> Self {
        let result = (|| -> Result<Self, String> {
            let path = root.join("reading-projections.json");
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(Self {
                        limits,
                        ..Default::default()
                    });
                },
                Err(e) => return Err(e.to_string()),
            };
            if bytes.len() > 2 * 1024 * 1024 {
                return Err("Reading state exceeds size limit".into());
            }
            if bytes.trim_ascii_start().starts_with(b"[") {
                return Err(crate::old_form::refusal(&path, "a bare list of choices"));
            }
            let SavedReading {
                pages,
                sources,
                choices,
                trails,
                scope,
            } = serde_json::from_slice(&bytes).map_err(|e| {
                if serde_json::from_slice(&bytes).is_ok_and(|saved| bare_anchor(&saved)) {
                    crate::old_form::refusal(&path, "a scope bookmark that is only its anchor")
                } else {
                    e.to_string()
                }
            })?;
            if choices.len() > limits.remembered_ids
                || sources.len() > limits.remembered_ids
                || trails.len() > 128
            {
                return Err("Too many reading projections".into());
            }
            if sources.contains(&Uuid::nil()) {
                return Err("Invalid source view".into());
            }
            scope
                .navigation
                .validate(|place| place.valid(), |bookmark| bookmark.validate())?;
            let mut state = Self {
                pages: crate::content::live_views::Lineages::restore(pages, limits.remembered_ids)?,
                sources,
                limits,
                scope,
                ..Default::default()
            };
            let mut seen = std::collections::BTreeSet::new();
            for choice in choices {
                choice.preferences.validate()?;
                if !seen.insert(choice.target) {
                    return Err("Duplicate reading projection".into());
                }
                let target = choice.target;
                if target.view == Some(target.member) {
                    return Err("Invalid reading identity".into());
                }
                if choice.active && state.active.insert(target.pane, target).is_some() {
                    return Err("Duplicate active reading view".into());
                }
                if let Some(trail) = choice.trail {
                    trail.validate()?;
                    if trail
                        .current()
                        .is_some_and(|v| (v.member, v.view) != (target.member, target.view))
                    {
                        return Err("Reading history belongs to a different view".into());
                    }
                    state.trails.insert(target, trail);
                }
                state.preferences.set(choice.target, choice.preferences);
                if let Some(anchor) = choice.anchor {
                    anchor.validate()?;
                    state.anchors.insert(choice.target, anchor);
                }
                if let Some(mut prog) = choice.progress {
                    if !prog.furthest.is_finite() {
                        return Err("Invalid reading progress".into());
                    }
                    prog.furthest = prog.furthest.clamp(0.0, 1.0);
                    if let Some(y) = prog.scroll_y.filter(|y| y.is_finite() && *y > 0.0) {
                        state.pending_scroll_restore.entry(target.member).or_insert(y);
                    } else {
                        prog.scroll_y = None;
                    }
                    state.progress.insert(choice.target, prog);
                }
            }
            state.preferences.validate()?;
            for (pane, trail) in trails {
                trail.validate()?;
                let Some(current) = trail.current() else {
                    continue;
                };
                let target = ReadTarget {
                    pane,
                    member: current.member,
                    view: current.view,
                    detached: false,
                };
                if state.active.insert(pane, target).is_some()
                    || state.trails.insert(target, trail).is_some()
                {
                    return Err("Duplicate reading trail".into());
                }
            }
            Ok(state)
        })();
        match result {
            Ok(state) => state,
            Err(error) => Self {
                load_error: Some(error),
                ..Default::default()
            },
        }
    }
    pub(crate) fn save(&self, root: &Path) -> Result<(), String> {
        if let Some(error) = &self.load_error {
            return Err(format!("Reading settings were not loaded: {error}"));
        }
        let targets: std::collections::BTreeSet<_> = self
            .preferences
            .keys()
            .chain(self.anchors.keys())
            .chain(self.progress.keys())
            .chain(self.trails.keys())
            .chain(self.active.values())
            .copied()
            .collect();
        let choices = targets
            .into_iter()
            .map(|target| Choice {
                target,
                preferences: self.preferences(target),
                trail: self.trails.get(&target).cloned(),
                active: self.active.get(&target.pane) == Some(&target),
                anchor: self.anchors.get(&target).cloned(),
                progress: self.progress.get(&target).copied(),
            })
            .collect();
        let saved = SavedReading {
            pages: self.pages.saved(),
            sources: self.sources.clone(),
            choices,
            trails: Vec::new(),
            scope: self.scope.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?;
        self.preferences.validate()?;
        if saved.choices.len() > self.limits.remembered_ids
            || saved.pages.len() > self.limits.remembered_ids
            || saved.sources.len() > self.limits.remembered_ids
            || bytes.len() > 2 * 1024 * 1024
        {
            return Err("Reading state exceeds size limit".into());
        }
        std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
        let temp = root.join(format!("reading-projections.{}.tmp", std::process::id()));
        std::fs::write(&temp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(temp, root.join("reading-projections.json")).map_err(|e| e.to_string())
    }

    pub fn mark_member_done(&mut self, member: Uuid) -> bool {
        let mut changed = false;
        for (target, prog) in &mut self.progress {
            if target.member == member && !prog.done {
                prog.done = true;
                changed = true;
            }
        }
        self.pending_scroll_restore.remove(&member);
        changed
    }

    pub(crate) fn record_progress(
        &mut self,
        target: ReadTarget,
        reached: f32,
        scroll_y: Option<f32>,
        moved: bool,
        reopen_threshold: f32,
    ) -> bool {
        let reached = reached.clamp(0.0, 1.0);
        let prev = self.progress.get(&target).copied().unwrap_or_default();
        let mut next = prev;
        if next.done {
            if moved && reached < reopen_threshold {
                next.done = false;
                next.furthest = reached;
            }
        } else if reached > next.furthest {
            next.furthest = reached;
        }
        next.scroll_y = scroll_y.filter(|y| y.is_finite() && *y > 0.0);
        let furthest_changed = (next.furthest - prev.furthest).abs() > 0.002;
        let done_changed = next.done != prev.done;
        let scroll_changed = match (next.scroll_y, prev.scroll_y) {
            (Some(a), Some(b)) => (a - b).abs() > 2.0,
            (None, None) => false,
            _ => true,
        };
        if furthest_changed || done_changed || scroll_changed {
            self.progress.insert(target, next);
            true
        } else {
            false
        }
    }
}
impl App {
    pub(crate) fn has_reading_controls(&self, target: ReadTarget) -> bool {
        !self.is_source(target)
            && self.content.facts(target.member).is_some_and(|facts| {
            facts.engine == "genet.reader"
                || facts.engine.starts_with("nematic.")
                || facts.engine == "mere.document"
                || facts.engine == "fleece.retained-clip"
        })
    }
    pub(crate) fn focused_read_target(&self) -> Option<ReadTarget> {
        let (node, appearance) = match self.focus {
            crate::surface::FocusTarget::Content { node, appearance } => (node, appearance),
            crate::surface::FocusTarget::Pane(pane) => {
                if let Some(target) = self.reading.active.get(&pane).filter(|t| t.detached) {
                    return Some(*target);
                }
                return self
                    .active_tile(pane)
                    .map(|view| self.read_target(pane, view));
            },
            _ => return None,
        };
        self.frisket
            .iter_leaves()
            .chain(
                self.lenses
                    .iter()
                    .flatten()
                    .flat_map(|layout| layout.iter_leaves()),
            )
            .filter(|(_, kind, _)| {
                matches!(
                    kind,
                    crate::panes::PaneContent::Workbench | crate::panes::PaneContent::Tile(_)
                )
            })
            .find_map(|(pane, _, _)| self.read_target_for_appearance(pane, node, appearance))
    }
    pub(crate) fn read_find_changed(
        &mut self,
        target: ReadTarget,
        query: String,
        result: Result<inker::DocumentFindState, String>,
    ) -> Vec<Effect> {
        if let Some(ui) = self
            .reading
            .find
            .get_mut(&target)
            .filter(|ui| ui.open && ui.input.text() == query)
        {
            ui.status = match result {
                Ok(state) => {
                    cambium::find_status(query.is_empty(), false, state.count, state.current)
                },
                Err(error) => cambium::find_failed(&error),
            };
        }
        vec![Effect::Redraw]
    }
    pub(crate) fn read_action(&mut self, action: ReadAction) -> Vec<Effect> {
        use cambium::ReadCommand as C;
        let (target, command) = match action {
            ReadAction::Close(target) => return self.close_reading_view(target),
            ReadAction::Query(target, input) => {
                let query = input.text().to_owned();
                if !self.reading.find.get(&target).is_some_and(|ui| ui.open) {
                    return Vec::new();
                }
                let ui = self.reading.find.get_mut(&target).unwrap();
                let changed = ui.input.text() != query;
                ui.input = input;
                if !changed {
                    return vec![Effect::Redraw];
                }
                return vec![
                    Effect::ReadFind {
                        target,
                        query,
                        step: None,
                        close: false,
                    },
                    Effect::Redraw,
                ];
            },
            ReadAction::Command(target, command) => (target, command),
        };
        if !self.workbench_for_pane(target.pane).is_some_and(|w| {
            w.has_tile(target.id()) && w.document_for_view(target.id()) == target.member
        }) {
            return Vec::new();
        }
        if command == C::Find && !self.has_reading_controls(target) {
            return self.update(Action::OpenDocumentFind);
        }
        let mut preferences = self.reading.preferences(target);
        match command {
            C::Appearance => {
                let ui = self.reading.find.entry(target).or_default();
                ui.appearance_open = !ui.appearance_open;
                return vec![Effect::Redraw];
            },
            C::ShowGraph => return self.reveal_reading_on_graph(target),
            C::Back | C::Forward => return self.step_reader_by(target, command == C::Forward, 1),
            C::Smaller => preferences.step_text(false),
            C::Larger => preferences.step_text(true),
            C::Narrower => preferences.step_column(false),
            C::Wider => preferences.step_column(true),
            C::Reset => preferences = Default::default(),
            C::Find | C::CloseFind | C::Next | C::Previous => {
                let ui = self.reading.find.entry(target).or_default();
                ui.open = command != C::CloseFind;
                let query = ui.input.text().to_owned();
                return vec![
                    Effect::ReadFind {
                        target,
                        query,
                        step: match command {
                            C::Next => Some(inker::DocumentFindDirection::Next),
                            C::Previous => Some(inker::DocumentFindDirection::Previous),
                            _ => None,
                        },
                        close: command == C::CloseFind,
                    },
                    Effect::Redraw,
                ];
            },
        }
        if self.reading.load_error.is_some() {
            return vec![Effect::Redraw];
        }
        self.reading.preferences.set(target, preferences);
        vec![Effect::SaveReadingPreferences, Effect::Redraw]
    }
}
