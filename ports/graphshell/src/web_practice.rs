mod controls;

use super::window;
use cartography::canvas::{ArrangementAction, Axes, BoardItem, CardMotion, PermittedActions};
use graphshell::{
    practice_disclosure::tone_labels as tones,
    practice_workspace::{
        PracticeAction, PracticeRuntimeConfig, PracticeSource, PracticeView, PracticeWorkspace,
        PracticeWorkspaceSnapshot, Selection,
    },
    projection_compile::{PRACTICE_CARD, default_definition, practice_compiler},
};
use scenograph::{Channel, ProjectionDefinition};
use scenomise::{host_dataset::HostDatasetV1, projection::CompiledProjection};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const STORAGE: &str = "graphshellPracticeWorkspaceV1";
const HISTORY_LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Face {
    pub(crate) label: String,
    pub(crate) detail: String,
    pub(crate) kind: &'static str,
    pub(crate) selected: bool,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

pub(crate) struct Control {
    pub(crate) id: String,
    pub(crate) face: Face,
    pub(crate) rect: [f32; 4],
    pub(crate) command: Option<String>,
    pub(crate) body: Option<String>,
}

#[derive(Default, Serialize)]
struct Metrics {
    frames: u64,
    presents: u64,
    compiles: u64,
    placement_solves: u64,
    placement_reuses: u64,
    layouts: u64,
    physics_ticks: u64,
    semantic_creates: u64,
    semantic_updates: u64,
    frame_cpu_ms: f64,
    max_frame_cpu_ms: f64,
}

#[derive(Serialize, Deserialize)]
struct SavedPractice {
    workspace: PracticeWorkspaceSnapshot,
    definition: ProjectionDefinition,
}

pub(super) struct PracticeHost {
    workspace: PracticeWorkspace,
    host: HostDatasetV1,
    definition: ProjectionDefinition,
    compiled: CompiledProjection,
    board: CardMotion,
    dirty: bool,
    extent: (u32, u32),
    metrics: Metrics,
    status: String,
    saved: bool,
    drawer: bool,
    history_start: usize,
    dragging: Option<(String, f32, f32)>,
    clock_ms: Option<f64>,
    accumulator_ms: f64,
    card_sizes: BTreeMap<String, (f32, f32)>,
    scene_fit: scenery::Camera,
    selected_tone: Option<String>,
    focus_view: bool,
}

fn encoded_axes(definition: &ProjectionDefinition) -> Axes {
    let field = |channel: &Channel| matches!(channel, Channel::Field(f) if !f.trim().is_empty());
    Axes {
        x: field(&definition.encoding.x),
        y: field(&definition.encoding.y),
    }
}

impl PracticeHost {
    pub(super) fn new(supplied: Option<Result<HostDatasetV1, String>>) -> Result<Self, String> {
        let host = supplied.ok_or(
            "The practice workspace needs a host dataset: data-dataset-src or ?dataset=",
        )??;
        let record = graphshell::practice_disclosure::comparison_from_host_dataset(&host)?;
        let source = PracticeSource {
            binding: record.source.clone(),
            revision: record.revision.clone(),
            occurrence_ids: [
                record.left.occurrence_id.clone(),
                record.right.occurrence_id.clone(),
            ]
            .into_iter()
            .collect(),
        };
        let workspace = PracticeWorkspace::new(
            source,
            record,
            PracticeRuntimeConfig {
                layout_id: "grid.default".into(),
                physics_enabled: true,
            },
            HISTORY_LIMIT,
        )
        .map_err(|e| format!("{e:?}"))?;
        let mut definition = default_definition(&host.dataset);
        definition.label = "Thursday practice".into();
        definition.appearance.title = "Thursday practice".into();
        definition.encoding.x = Channel::Field("x".into());
        definition.encoding.y = Channel::Field("y".into());
        let compiled = host
            .compile(practice_compiler(), &definition)
            .map_err(|e| format!("{e:?}"))?
            .projection;
        let mut board = CardMotion::new();
        board.set_encoded_axes(encoded_axes(&definition));
        Ok(Self {
            workspace,
            host,
            definition,
            compiled,
            board,
            dirty: true,
            extent: (0, 0),
            metrics: Metrics {
                compiles: 1,
                placement_solves: 1,
                ..Default::default()
            },
            status: "Unsaved comparison · source objects stay in Woodshed".into(),
            saved: false,
            drawer: false,
            history_start: 0,
            dragging: None,
            clock_ms: None,
            accumulator_ms: 0.0,
            card_sizes: BTreeMap::new(),
            scene_fit: scenery::Camera::default(),
            selected_tone: None,
            focus_view: false,
        })
    }

    pub(super) fn needs_frame(&self) -> bool {
        self.dirty
            || (self.workspace.location().view == PracticeView::Relations
                && self.workspace.runtime().physics_enabled
                && self.board.is_settling())
    }

    fn sync_slots(&mut self, width: u32, height: u32) {
        let bounds = self.compiled.scene.bounds;
        let available_w = (width as f32 - 64.0).max(220.0);
        let available_h = (height as f32 - 400.0).max(190.0);
        let mut camera = scenery::fit_rect(
            &scenery::Camera::default(),
            sceno::Size2::new(available_w, available_h),
            bounds,
            &scenery::FitSettings {
                scale: (None, Some(1.5)),
                ..Default::default()
            },
        )
        .unwrap_or_default();
        camera.pan(sceno::Vec2::new((width as f32 - available_w) * 0.5, 216.0));
        self.scene_fit = camera;
        let scale = camera.zoom;
        if self.dragging.take().is_some() {
            self.board.cancel_drag();
        }
        self.card_sizes.clear();
        let has_forms = !self.compiled.scene.relation_constraints.is_empty()
            || self
                .compiled
                .scene
                .relations
                .iter()
                .any(|r| r.form != sceno::RelationForm::Stroke);
        let stacked = width < 480 && !has_forms;
        let items = self
            .compiled
            .scene
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let instance = sceno::InstanceId(i as u32);
                let id = self.compiled.occurrence_by_instance.get(&instance)?.clone();
                if !item.visible {
                    return None;
                }
                let world = scenery::unit::world_map(&self.compiled.scene, instance)?;
                let at = camera.to_screen(world.translate);
                let size = if stacked {
                    (width.saturating_sub(48) as f32, PRACTICE_CARD.h)
                } else {
                    let size = world
                        .bounds_of(sceno::Rect::new(sceno::Vec2::ZERO, PRACTICE_CARD))
                        .size;
                    (size.w * scale, size.h * scale)
                };
                self.card_sizes.insert(id.clone(), size);
                Some(BoardItem {
                    id,
                    site: "practice".into(),
                    slot: if stacked {
                        (24.0, 240.0 + i as f32 * 86.0)
                    } else {
                        (at.x, at.y)
                    },
                })
            })
            .collect();
        if !self.workspace.runtime().physics_enabled {
            self.board = CardMotion::new();
        }
        self.sync_permitted();
        self.board.set_encoded_axes(encoded_axes(&self.definition));
        self.board.sync(items);
        if !self.workspace.runtime().physics_enabled {
            self.board.halt();
        }
        self.clock_ms = None;
        self.accumulator_ms = 0.0;
    }

    fn sync_permitted(&mut self) {
        self.board
            .set_permitted_actions(if self.workspace.runtime().physics_enabled {
                PermittedActions::all()
            } else {
                PermittedActions::without(ArrangementAction::Drag)
            });
    }

    pub(super) fn command(&mut self, command: &str) -> Result<(), String> {
        let before = self.workspace.snapshot();
        let action = match command {
            "relations" => Some(PracticeAction::SelectView(PracticeView::Relations)),
            "compare" => Some(PracticeAction::SelectView(PracticeView::Compare)),
            "history" => {
                self.history_start = self.workspace.history().len().saturating_sub(4);
                Some(PracticeAction::SelectView(PracticeView::History))
            },
            "relation" => Some(PracticeAction::Select(Selection::Comparison)),
            _ => command
                .strip_prefix("select:")
                .map(|id| PracticeAction::Select(Selection::Occurrence(id.into()))),
        };
        if let Some(action) = action {
            self.workspace
                .reduce(action)
                .map_err(|e| format!("{e:?}"))?;
            self.selected_tone = None;
        } else if let Some(id) = command.strip_prefix("return:") {
            self.workspace
                .reduce(PracticeAction::ReturnTo(
                    id.parse().map_err(|_| "Invalid history entry")?,
                ))
                .map_err(|e| format!("{e:?}"))?;
            self.focus_view = true;
        } else if let Some(tone) = command.strip_prefix("tone:") {
            self.selected_tone = Some(tone.into());
            self.workspace
                .reduce(PracticeAction::Select(Selection::Comparison))
                .map_err(|e| format!("{e:?}"))?;
        } else {
            match command {
                "spaces" => self.drawer = !self.drawer,
                "older" => self.history_start = self.history_start.saturating_sub(4),
                "newer" => {
                    self.history_start = (self.history_start + 4)
                        .min(self.workspace.history().len().saturating_sub(1))
                },
                "grid" | "scatter" => {
                    let mut definition = self.definition.clone();
                    definition.arrangement.kind = format!("{command}.default");
                    let compiled = self
                        .host
                        .refresh(practice_compiler(), &self.compiled, &definition)
                        .map_err(|e| format!("{e:?}"))?
                        .projection;
                    self.workspace
                        .set_runtime(PracticeRuntimeConfig {
                            layout_id: definition.arrangement.kind.clone(),
                            physics_enabled: self.workspace.runtime().physics_enabled,
                        })
                        .map_err(|e| format!("{e:?}"))?;
                    self.definition = definition;
                    self.metrics.placement_reuses += u64::from(compiled.placement_reused);
                    self.metrics.placement_solves += u64::from(!compiled.placement_reused);
                    let placement_changed = !compiled.placement_reused;
                    self.compiled = compiled;
                    self.metrics.compiles += 1;
                    if placement_changed {
                        self.sync_slots(self.extent.0, self.extent.1);
                    }
                },
                "motion" => {
                    let enabled = !self.workspace.runtime().physics_enabled;
                    self.workspace
                        .set_runtime(PracticeRuntimeConfig {
                            layout_id: self.definition.arrangement.kind.clone(),
                            physics_enabled: enabled,
                        })
                        .map_err(|e| format!("{e:?}"))?;
                    if enabled {
                        self.sync_slots(self.extent.0, self.extent.1);
                    } else {
                        self.sync_permitted();
                        self.board.halt();
                        self.dragging = None;
                    }
                },
                "save" => {
                    let saved = SavedPractice {
                        workspace: self.workspace.snapshot(),
                        definition: self.definition.clone(),
                    };
                    let storage = window()?
                        .local_storage()
                        .map_err(|_| "Storage unavailable")?
                        .ok_or("Storage unavailable")?;
                    let json = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
                    if json.len() > 256 * 1024 {
                        return Err("Workspace exceeds the bounded save size".into());
                    }
                    storage
                        .set_item(STORAGE, &json)
                        .map_err(|_| "Storage write failed")?;
                    self.status = "Saved comparison and workspace on this device".into();
                    self.saved = true;
                },
                "reopen" => {
                    let storage = window()?
                        .local_storage()
                        .map_err(|_| "Storage unavailable")?
                        .ok_or("Storage unavailable")?;
                    let json = storage
                        .get_item(STORAGE)
                        .map_err(|_| "Storage read failed")?
                        .ok_or("No saved practice workspace")?;
                    if json.len() > 256 * 1024 {
                        return Err("Saved workspace exceeds the bounded input size".into());
                    }
                    let saved: SavedPractice =
                        serde_json::from_str(&json).map_err(|e| e.to_string())?;
                    if saved.workspace.runtime.layout_id != saved.definition.arrangement.kind {
                        return Err("Saved layout disagrees with recipe".into());
                    }
                    let compiled = self
                        .host
                        .refresh(practice_compiler(), &self.compiled, &saved.definition)
                        .map_err(|e| format!("{e:?}"))?
                        .projection;
                    let workspace = PracticeWorkspace::reopen(
                        saved.workspace,
                        self.workspace.source().clone(),
                        self.workspace.comparison().clone(),
                        HISTORY_LIMIT,
                    )
                    .map_err(|e| format!("{e:?}"))?;
                    self.workspace = workspace;
                    self.definition = saved.definition;
                    self.metrics.placement_reuses += u64::from(compiled.placement_reused);
                    self.metrics.placement_solves += u64::from(!compiled.placement_reused);
                    self.compiled = compiled;
                    self.metrics.compiles += 1;
                    self.sync_slots(self.extent.0, self.extent.1);
                    self.status = "Reopened saved comparison, selection and history".into();
                    self.saved = true;
                    self.selected_tone = None;
                    self.focus_view = true;
                },
                _ => return Err(format!("Unknown practice action {command}")),
            }
        }
        if command != "save" && command != "reopen" && before != self.workspace.snapshot() {
            self.saved = false;
            self.status = "Workspace changed · Save to keep this view".into();
        }
        self.dirty = true;
        Ok(())
    }

    pub(crate) fn advance(&mut self, width: u32, height: u32, host_ms: f64) -> bool {
        self.metrics.frames += 1;
        if self.extent != (width, height) {
            self.extent = (width, height);
            self.sync_slots(width, height);
            self.dirty = true;
        }
        let active = self.workspace.location().view == PracticeView::Relations
            && self.workspace.runtime().physics_enabled;
        let mut moved = false;
        if active && self.board.is_settling() {
            let elapsed = self
                .clock_ms
                .map(|last| (host_ms - last).clamp(0.0, 50.0))
                .unwrap_or(1000.0 / 60.0);
            self.accumulator_ms += elapsed;
            while self.accumulator_ms >= 1000.0 / 60.0 && self.board.is_settling() {
                self.board.tick();
                self.metrics.physics_ticks += 1;
                self.accumulator_ms -= 1000.0 / 60.0;
                moved = true;
            }
        }
        self.clock_ms = Some(host_ms);
        if !self.dirty && !moved {
            return false;
        }
        self.dirty = false;
        true
    }

    pub(crate) fn board_pointer(
        &mut self,
        id: &str,
        phase: cambium::PointerPhase,
        px: f32,
        py: f32,
    ) -> bool {
        match phase {
            cambium::PointerPhase::Down => {
                let Some((x, y)) = self.board.position(id) else {
                    return false;
                };
                if !self.board.drag_start(id) {
                    return false;
                }
                self.dragging = Some((id.into(), px - x, py - y));
            },
            cambium::PointerPhase::Move => {
                let Some((active, dx, dy)) = &self.dragging else {
                    return false;
                };
                if active != id {
                    return false;
                }
                let Some(size) = self.card_sizes.get(id) else {
                    return false;
                };
                self.board.drag_move(
                    (px - dx).clamp(8.0, (self.extent.0 as f32 - size.0 - 8.0).max(8.0)),
                    (py - dy).clamp(216.0, (self.extent.1 as f32 - 180.0 - size.1).max(216.0)),
                );
            },
            cambium::PointerPhase::Up | cambium::PointerPhase::Cancel => {
                if self
                    .dragging
                    .as_ref()
                    .is_none_or(|(active, _, _)| active != id)
                {
                    return false;
                }
                self.dragging = None;
                if phase == cambium::PointerPhase::Cancel {
                    self.board.cancel_drag();
                } else {
                    self.board.drag_end();
                }
            },
        }
        self.dirty = true;
        true
    }
    pub(crate) fn relation_lines(&self) -> Vec<([f32; 4], bool)> {
        let mut lines = Vec::new();
        if self.workspace.location().view != PracticeView::Relations {
            return lines;
        }
        let record = self.workspace.comparison();
        if let Some((rx, ry)) = self.board.position(&record.relation().id)
            && let Some(relation) = self.card_sizes.get(&record.relation().id)
        {
            for id in [&record.left.occurrence_id, &record.right.occurrence_id] {
                if let Some((x, y)) = self.board.position(id)
                    && let Some(size) = self.card_sizes.get(id)
                {
                    lines.push((
                        [x + size.0 * 0.5, y + size.1, rx + relation.0 * 0.5, ry],
                        true,
                    ));
                }
            }
        }
        let center = |instance: &sceno::InstanceId| {
            self.compiled
                .occurrence_by_instance
                .get(instance)
                .and_then(|id| self.board.position(id).zip(self.card_sizes.get(id)))
                .map(|((x, y), size)| (x + size.0 * 0.5, y + size.1 * 0.5))
        };
        for relation in &self.compiled.scene.relations {
            if relation.form != sceno::RelationForm::Stroke {
                continue;
            }
            if let (Some((fx, fy)), Some((tx, ty))) = (center(&relation.from), center(&relation.to))
            {
                lines.push(([fx, fy, tx, ty], false));
            }
        }
        lines
    }
    pub(crate) fn set_error(&mut self, error: String) {
        self.status = error;
        self.dirty = true;
    }
    pub(crate) fn fields(&self) -> Result<Vec<(&'static str, String)>, String> {
        Ok([
            (
                "data-practice-view",
                format!("{:?}", self.workspace.location().view).to_lowercase(),
            ),
            (
                "data-practice-selection",
                match &self.workspace.location().selection {
                    Selection::Comparison => "comparison".into(),
                    Selection::Occurrence(id) => id.clone(),
                },
            ),
            (
                "data-practice-history",
                self.workspace.history().len().to_string(),
            ),
            ("data-practice-saved", self.saved.to_string()),
            (
                "data-practice-layout",
                self.definition.arrangement.kind.clone(),
            ),
            (
                "data-practice-motion",
                self.workspace.runtime().physics_enabled.to_string(),
            ),
            (
                "data-practice-settling",
                self.board.is_settling().to_string(),
            ),
            (
                "data-practice-relations",
                self.compiled.scene.relations.len().to_string(),
            ),
            (
                "data-practice-encoded-drift",
                format!("{:.3}", self.board.encoded_drift()),
            ),
            (
                "data-practice-metrics",
                serde_json::to_string(&self.metrics).map_err(|e| e.to_string())?,
            ),
        ]
        .into_iter()
        .collect())
    }
}
