use super::*;
use cambium::{
    TabBar, TabBarNames, TabItem, button, disclosure_trigger, el, lens, tab_bar_view,
    text_field_typed,
};
use cartography::canvas::PhysicsLaw;
use cartography::canvas::dynamics_recipe::preset_slot;
use cartography::canvas::projection_dynamics::ProjectionDynamics;
use graphshell::local_projection::{
    compile_editor, compile_editor_with_partition_focus, draft_from_definition, snapshot_editor,
};
use graphshell::product::ProductHost;
use graphshell::projection_compile::default_definition;
use graphshell::projection_compile::initial_projection_draft;
use graphshell::projection_dynamics_compare::{
    DynamicsComparison, compare_arrangements_dynamics, compare_dynamics,
};
use graphshell::projection_save::{PendingSave, SaveAck};
use sceno::InstanceId;
use scenograph::Channel;
use projection_editor::{DraftEdit, ProjectionEditor, ProjectionPanel};
use scenomise::projection::{CompiledProjection, ProjectionDataset, ProjectionSnapshot};
mod comparison;
mod contexts;
mod crystal;
mod options;
mod partition_zoom;
mod scene_marks;
use scenograph::swatch::AxisKind;
use scenomise::host_dataset::{parse_host_dataset, route_relationships};
use scenomise::projection::DisclosedRelationship;
const PRACTICE: &str = include_str!("../../../web/fixtures/woodshed-stage.json");

pub(super) const FIELDS: [(&str, &str, ProjectionPanel); 17] = [
    (
        "source.authority",
        "Source authority",
        ProjectionPanel::Source,
    ),
    ("source.domain", "Source domain", ProjectionPanel::Source),
    (
        "source.resource",
        "Source resource",
        ProjectionPanel::Source,
    ),
    ("reading.key", "Reading key", ProjectionPanel::Reading),
    ("encoding.x", "X field", ProjectionPanel::Encoding),
    ("encoding.y", "Y field", ProjectionPanel::Encoding),
    ("encoding.label", "Label field", ProjectionPanel::Encoding),
    (
        "arrangement.kind",
        "Arrangement kind",
        ProjectionPanel::Arrangement,
    ),
    (
        "arrangement.direction",
        "Arrangement direction",
        ProjectionPanel::Arrangement,
    ),
    (
        "arrangement.spacing",
        "Arrangement spacing",
        ProjectionPanel::Arrangement,
    ),
    (
        "appearance.realization",
        "Realization",
        ProjectionPanel::Preview,
    ),
    (
        "appearance.title",
        "Projection title",
        ProjectionPanel::Preview,
    ),
    ("dynamics.spec", "Dynamics spec", ProjectionPanel::Preview),
    (
        "dynamics.bound",
        "Preview step limit",
        ProjectionPanel::Preview,
    ),
    ("provenance.author", "Author", ProjectionPanel::Provenance),
    (
        "provenance.source_revision",
        "Source revision",
        ProjectionPanel::Provenance,
    ),
    (
        "provenance.note",
        "Provenance note",
        ProjectionPanel::Provenance,
    ),
];

pub(super) struct ProjectionControls {
    pub(super) open: bool,
    editor: ProjectionEditor,
    pub(super) inputs: Vec<TextInput>,
    values: Vec<String>,
    dataset: Option<ProjectionDataset>,
    compiled: Option<CompiledProjection>,
    selected: Option<String>,
    contexts: contexts::State,
    status: String,
    solves: u64,
    reuses: u64,
    saves: u64,
    generation: u64,
    pending_save: Option<PendingSave>,
    pub(super) options: Vec<options::OptionRow>,
    options_kind: String,
    comparing: bool,
    comparison: Option<graphshell::projection_compare::Comparison>,
    dynamics: Option<ProjectionDynamics>,
    dynamics_comparison: Option<DynamicsComparison>,
    compare_dynamics: bool,
    compare_slots: Option<(AxisKind, sceno::Rect)>,
    relationships: Vec<DisclosedRelationship>,
    crystal_drag: Option<crystal::Drag>,
    settle_bound: Option<u32>,
    motion_paused: bool,
    compare_column: usize,
    compare_row: usize,
}
impl Default for ProjectionControls {
    fn default() -> Self {
        let mut controls = Self {
            open: false,
            editor: ProjectionEditor::new(initial_projection_draft()),
            inputs: Vec::new(),
            values: Vec::new(),
            dataset: None,
            compiled: None,
            selected: None,
            contexts: contexts::State::default(),
            status: String::new(),
            solves: 0,
            reuses: 0,
            saves: 0,
            generation: 0,
            pending_save: None,
            options: Vec::new(),
            options_kind: String::new(),
            comparing: false,
            comparison: None,
            dynamics: None,
            dynamics_comparison: None,
            compare_dynamics: false,
            compare_slots: None,
            relationships: Vec::new(),
            crystal_drag: None,
            settle_bound: Some(60),
            motion_paused: false,
            compare_column: 0,
            compare_row: 0,
        };
        controls.sync_fields();
        controls
    }
}
impl ProjectionControls {
    fn sync_fields(&mut self) {
        let d = self.editor.draft();
        let channel = |c: &Channel| match c {
            Channel::Field(v) | Channel::Constant(v) => v.clone(),
        };
        self.values = vec![
            d.source.authority.clone(),
            d.source.domain.clone(),
            d.source.resource.clone(),
            d.reading.key.clone(),
            channel(&d.encoding.x),
            channel(&d.encoding.y),
            d.encoding.label.as_ref().map(channel).unwrap_or_default(),
            d.arrangement.kind.clone(),
            d.arrangement.direction.clone(),
            d.arrangement.spacing.to_string(),
            d.appearance.realization.clone(),
            d.appearance.title.clone(),
            d.dynamics
                .as_ref()
                .map_or_else(String::new, |slot| slot.spec.clone()),
            self.settle_bound
                .map_or_else(String::new, |bound| bound.to_string()),
            d.provenance.author.clone(),
            d.provenance
                .source_revision
                .as_ref()
                .map(|revision| revision.as_str().to_owned())
                .unwrap_or_default(),
            d.provenance.note.clone(),
        ];
        self.inputs = self.values.iter().map(TextInput::new).collect();
        self.contexts.sync(&d.marks.contexts);
        self.sync_options();
    }
    pub(super) fn changed(&self) -> bool {
        self.inputs
            .iter()
            .zip(&self.values)
            .any(|(input, value)| input.text() != value)
            || self.options.iter().any(|row| row.value() != row.previous)
    }
    pub(super) fn apply_fields(&mut self) {
        for (index, input) in self.inputs.iter().enumerate() {
            if input.text() != self.values[index] {
                self.values[index] = input.text().into();
                if FIELDS[index].0 == "dynamics.bound" {
                    self.settle_bound = input.text().parse().ok();
                    continue;
                }
                self.status = match self.editor.edit_field(
                    FIELDS[index].0,
                    input.text(),
                    js_sys::Date::now() as u64,
                    graphshell::projection_compile::practice_compiler().registry(),
                ) {
                    Ok(()) => format!("Edited · {}", FIELDS[index].0),
                    Err(error) => error,
                };
            }
        }
        self.apply_options();
        self.refresh();
    }
    fn refresh(&mut self) {
        let focus = self
            .compiled
            .as_ref()
            .and_then(CompiledProjection::partition_focus)
            .map(str::to_owned);
        self.refresh_with_partition_focus(focus.as_deref());
    }

    fn refresh_with_partition_focus(&mut self, group: Option<&str>) {
        let Some(dataset) = &self.dataset else { return };
        match compile_editor_with_partition_focus(
            &self.editor,
            dataset,
            self.compiled.as_ref(),
            self.selected.as_deref(),
            group,
        )
        .and_then(|mut compiled| {
            if !self.relationships.is_empty() {
                route_relationships(&mut compiled, dataset, &self.relationships)
                    .map_err(relationship_issues)?;
            }
            let definition = self.editor.draft().to_definition().map_err(|issues| {
                issues
                    .iter()
                    .map(|issue| format!("{}: {}", issue.field, issue.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
            let dynamics = definition
                .dynamics
                .as_ref()
                .map(|slot| {
                    ProjectionDynamics::new(&definition, &compiled, slot)
                        .map_err(|error| error.to_string())
                })
                .transpose()?;
            Ok((compiled, dynamics))
        }) {
            Ok((compiled, dynamics)) => {
                if compiled.placement_reused {
                    self.reuses += 1;
                } else {
                    self.solves += 1;
                }
                let keep_dynamics = compiled.placement_reused
                    && self.editor.draft().dynamics.as_ref().is_some_and(|slot| {
                        self.dynamics
                            .as_mut()
                            .is_some_and(|preview| preview.refresh_display(slot, &compiled.scene))
                    });
                self.compiled = Some(compiled);
                if !keep_dynamics {
                    self.dynamics = dynamics;
                }
            },
            Err(error) => {
                self.compiled = None;
                self.dynamics = None;
                self.status = error;
            },
        }
        self.refresh_comparison();
    }
    pub(super) fn needs_frame(&self) -> bool {
        !self.motion_paused
            && if self.comparing {
                self.dynamics_comparison
                    .as_ref()
                    .is_some_and(DynamicsComparison::is_running)
            } else {
                self.dynamics
                    .as_ref()
                    .is_some_and(ProjectionDynamics::is_running)
            }
    }
    pub(super) fn advance(&mut self) -> bool {
        if !self.needs_frame() {
            return false;
        }
        if self.comparing {
            if let Some(preview) = &mut self.dynamics_comparison {
                match preview.tick() {
                    Ok(_) => self.comparison = Some(preview.comparison.clone()),
                    Err(error) => {
                        self.status = error;
                        self.motion_paused = true;
                    },
                }
            }
        } else if let Some(preview) = &mut self.dynamics {
            if let Err(error) = preview.tick() {
                self.status = error.to_string();
                self.motion_paused = true;
            }
        }
        true
    }
    fn refresh_comparison(&mut self) {
        self.comparison = None;
        self.dynamics_comparison = None;
        if !self.comparing {
            return;
        }
        let Some(dataset) = &self.dataset else {
            return;
        };
        let layout = graphshell::projection_compare::FacetLayout {
            cell: sceno::Size2::new(220.0, 150.0),
            gap: 16.0,
            heading: 28.0,
        };
        let draft = self.editor.draft();
        if let Some((axis, viewport)) = self.compare_slots {
            match graphshell::projection_compare::compare_slots(
                draft,
                dataset,
                &self.relationships,
                self.selected.as_deref(),
                &layout,
                axis,
                viewport,
            ) {
                Ok(comparison) => self.comparison = Some(comparison),
                Err(error) => self.status = error,
            }
        } else if self.compare_dynamics || draft.dynamics.is_some() {
            let result = self
                .settle_bound
                .ok_or_else(|| "Choose a preview step limit to compare dynamics".to_string())
                .and_then(|bound| {
                    if self.compare_dynamics {
                        let choices = PhysicsLaw::ALL
                            .iter()
                            .map(|law| {
                                preset_slot(law.id()).map(|slot| (law.label().to_string(), slot))
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        compare_dynamics(
                            draft,
                            dataset,
                            self.selected.as_deref(),
                            &choices,
                            bound,
                            &layout,
                        )
                    } else {
                        compare_arrangements_dynamics(
                            draft,
                            dataset,
                            self.selected.as_deref(),
                            bound,
                            &layout,
                        )
                    }
                });
            match result {
                Ok(preview) => {
                    self.comparison = Some(preview.comparison.clone());
                    self.dynamics_comparison = Some(preview);
                },
                Err(error) => self.status = error,
            }
        } else {
            match graphshell::projection_compare::compare_arrangements(
                draft,
                dataset,
                self.selected.as_deref(),
                &layout,
            ) {
                Ok(comparison) => self.comparison = Some(comparison),
                Err(error) => self.status = error,
            }
        }
        if let Some(comparison) = &self.comparison {
            (self.compare_column, self.compare_row) =
                graphshell::retained_policy::clamp_comparison_page(
                    (self.compare_column, self.compare_row),
                    comparison.facet.columns.labels.len(),
                    comparison
                        .facet
                        .rows
                        .as_ref()
                        .map_or(1, |axis| axis.labels.len()),
                );
        }
    }
    fn replace_editor(&mut self, editor: ProjectionEditor) {
        self.editor = editor;
        self.crystal_drag = None;
        self.contexts = contexts::State::default();
        self.generation += 1;
    }
    pub(super) fn saved(&mut self) {
        let Some(pending) = self.pending_save.take() else {
            return;
        };
        self.status = match pending.acknowledge(self.dataset.as_ref(), self.generation) {
            SaveAck::Current => {
                self.editor.mark_saved();
                self.saves += 1;
                if self.dataset.is_some() {
                    "Saved executable projection".into()
                } else {
                    "Saved projection".into()
                }
            },
            SaveAck::EarlierDataset => "Saved projection was for an earlier dataset".into(),
            SaveAck::EarlierDraft => "Saved projection was for an earlier draft".into(),
        };
    }
}

mod commands;
mod editor_view;
pub(in crate::web_tree) use editor_view::{editor, section};

fn assigned_clip(style: &mut String, footprint: &sceno::Footprint, bounds: sceno::Rect) {
    use std::fmt::Write as _;
    let sceno::Footprint::Polygon { points } = footprint else {
        return;
    };
    if bounds.size.w <= 0.0 || bounds.size.h <= 0.0 {
        return;
    }
    style.push_str("clip-path:polygon(");
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            style.push(',');
        }
        let x = 100.0 * (point.x - bounds.origin.x) / bounds.size.w;
        let y = 100.0 * (point.y - bounds.origin.y) / bounds.size.h;
        let _ = write!(style, "{x}% {y}%");
    }
    style.push_str(");");
}

fn relationship_issues(issues: Vec<scenomise::projection::CompileIssue>) -> String {
    issues
        .into_iter()
        .map(|issue| issue.message)
        .collect::<Vec<_>>()
        .join(". ")
}
