use super::*;

impl SavedProduct {
    pub(in crate::web_tree) fn context_workspace_open(&self) -> bool {
        self.projection.open && !self.projection.editor.draft().marks.contexts.is_empty()
    }

    pub(in crate::web_tree) fn load_projection_input(
        &mut self,
        json: &str,
        definition: Option<&str>,
    ) {
        let result = (|| {
            let value: serde_json::Value =
                serde_json::from_str(json).map_err(|e| format!("Source load failed: {e}"))?;
            let (dataset, relationships) = if value.get("schema").is_some() {
                let host =
                    parse_host_dataset(json).map_err(|e| format!("Source load failed: {e}"))?;
                (host.dataset, host.relationships)
            } else {
                (
                    serde_json::from_value(value)
                        .map_err(|e| format!("Source load failed: {e}"))?,
                    Vec::new(),
                )
            };
            let definition = definition
                .map(serde_json::from_str)
                .transpose()
                .map_err(|e| format!("Recipe load failed: {e}"))?
                .unwrap_or_else(|| default_definition(&dataset));
            let editor = ProjectionEditor::new(draft_from_definition(&definition));
            let mut compiled = compile_editor(&editor, &dataset, None, None)?;
            if !relationships.is_empty() {
                route_relationships(&mut compiled, &dataset, &relationships)
                    .map_err(relationship_issues)?;
            }
            let dynamics = definition
                .dynamics
                .as_ref()
                .map(|slot| {
                    ProjectionDynamics::new(&definition, &compiled, slot)
                        .map_err(|error| error.to_string())
                })
                .transpose()?;
            Ok::<_, String>((dataset, relationships, editor, compiled, dynamics))
        })();
        match result {
            Ok((dataset, relationships, editor, compiled, dynamics)) => {
                let p = &mut self.projection;
                p.replace_editor(editor);
                p.dataset = Some(dataset);
                p.compiled = Some(compiled);
                p.relationships = relationships;
                p.dynamics = dynamics;
                p.selected = None;
                p.refresh_comparison();
                p.open = true;
                p.solves += 1;
                p.sync_fields();
                p.status = "Host dataset loaded".into();
            },
            Err(error) => self.projection.status = error,
        }
    }

    pub(in crate::web_tree) fn projection_fields(
        &self,
        mut snapshot: ProbeSnapshot,
    ) -> ProbeSnapshot {
        let p = &self.projection;
        for (name, value) in [
            (
                "projection-compare",
                if p.comparing { "on" } else { "off" }.into(),
            ),
            (
                "projection-compare-cells",
                p.comparison
                    .as_ref()
                    .map_or(0, |c| c.cells.len())
                    .to_string(),
            ),
            (
                "projection-arrangement",
                p.editor
                    .draft()
                    .arrangement
                    .kind
                    .trim_end_matches(".default")
                    .into(),
            ),
            (
                "projection-node-mark",
                p.editor
                    .draft()
                    .marks
                    .node
                    .as_ref()
                    .map_or_else(|| "default".into(), |mark| mark.label()),
            ),
            (
                "projection-relation-form",
                p.editor
                    .draft()
                    .marks
                    .relation
                    .map_or("default", |form| form.id())
                    .into(),
            ),
            (
                "projection-field-form",
                p.editor
                    .draft()
                    .marks
                    .field
                    .and_then(|form| serde_json::to_value(form).ok())
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_else(|| "default".into()),
            ),
            (
                "projection-frame",
                p.editor
                    .draft()
                    .frame
                    .as_ref()
                    .map_or("default", |frame| frame.kind().id())
                    .into(),
            ),
            (
                "projection-frame-contained",
                p.compiled
                    .as_ref()
                    .is_some_and(|compiled| {
                        scene_marks::bounded_frame_contains_items(&compiled.scene)
                    })
                    .to_string(),
            ),
            ("projection-executable", p.compiled.is_some().to_string()),
            (
                "projection-occurrences",
                p.dataset
                    .as_ref()
                    .map_or(0, |d| d.occurrences.len())
                    .to_string(),
            ),
            (
                "projection-selected-occurrence",
                p.selected.clone().unwrap_or_default(),
            ),
            (
                "projection-dynamics",
                if p.dynamics.is_some() { "on" } else { "off" }.into(),
            ),
            (
                "projection-dynamics-ticks",
                p.dynamics
                    .as_ref()
                    .map_or(0, ProjectionDynamics::ticks)
                    .to_string(),
            ),
            ("projection-motion-paused", p.motion_paused.to_string()),
            (
                "projection-step-limit",
                p.settle_bound
                    .map_or_else(String::new, |bound| bound.to_string()),
            ),
            (
                "projection-compare-axis",
                p.compare_slots
                    .map(|(axis, _)| scene_marks::axis_id(axis))
                    .unwrap_or(if p.compare_dynamics {
                        "dynamics"
                    } else {
                        "scope"
                    })
                    .into(),
            ),
            (
                "projection-compare-refused",
                p.comparison
                    .as_ref()
                    .map_or(0, |c| c.refused.len())
                    .to_string(),
            ),
            ("projection-placement-solves", p.solves.to_string()),
            ("projection-placement-reuses", p.reuses.to_string()),
            ("projection-editor-save-count", p.saves.to_string()),
            ("projection-editor-dirty", p.editor.is_dirty().to_string()),
            (
                "session-store",
                if self.saving {
                    "pending"
                } else if self.save_state == "error" {
                    "failed"
                } else if self.app.as_ref().is_some_and(|app| app.host.has_unstored()) {
                    "unstored"
                } else if self.app.is_none() {
                    "pending"
                } else {
                    "stored"
                }
                .into(),
            ),
        ] {
            snapshot = snapshot.with_field(name, value);
        }
        let snapshot = partition_zoom::add_snapshot(snapshot, p.compiled.as_ref());
        crystal::add_snapshot(snapshot, p.compiled.as_ref())
    }
    pub(in crate::web_tree::product) fn projection_action(&mut self, action: &str) -> Result<(), String> {
        if matches!(action, "save" | "undo-save" | "redo-save") {
            self.view_only()?;
        }
        if self.selection_locked() {
            return Err("A save is pending".into());
        }
        let p = &mut self.projection;
        p.open = true;
        match action {
            "load" => {
                let dataset: ProjectionDataset =
                    serde_json::from_str(PRACTICE).map_err(|e| e.to_string())?;
                p.replace_editor(ProjectionEditor::new(draft_from_definition(
                    &default_definition(&dataset),
                )));
                p.editor.select_panel(ProjectionPanel::Preview);
                p.relationships.clear();
                p.dataset = Some(dataset);
                p.compiled = None;
                p.selected = None;
                p.refresh();
                p.sync_fields();
                p.status = "Practice Set loaded · unsaved".into();
            },
            "undo" | "redo" => {
                let changed = if action == "undo" {
                    p.editor.undo()
                } else {
                    p.editor.redo()
                };
                if changed {
                    p.refresh();
                    p.sync_fields();
                }
                p.status = if changed {
                    format!(
                        "{} · {}",
                        if action == "undo" { "Undone" } else { "Redone" },
                        p.editor.panel().label()
                    )
                } else {
                    format!("Nothing to {action}")
                };
            },
            "grid" | "scatter" => {
                let arrangement = scenomise::arrangement::with_kind(
                    &p.editor.draft().arrangement,
                    if action == "grid" {
                        "grid.default"
                    } else {
                        "scatter.default"
                    },
                    graphshell::projection_compile::practice_compiler().registry(),
                );
                p.editor.reduce(
                    DraftEdit::SetArrangement(arrangement),
                    js_sys::Date::now() as u64,
                );
                p.editor.break_run();
                p.refresh();
                p.sync_fields();
            },
            "compare" | "compare-dynamics" => {
                let dynamics = action == "compare-dynamics";
                p.comparing =
                    !p.comparing || p.compare_slots.is_some() || p.compare_dynamics != dynamics;
                p.compare_slots = None;
                p.compare_dynamics = dynamics;
                p.refresh_comparison();
            },
            "motion" => p.motion_paused = !p.motion_paused,
            "compare-left" | "compare-right" | "compare-up" | "compare-down" => {
                if let Some(comparison) = &p.comparison {
                    match action {
                        "compare-left" => p.compare_column = p.compare_column.saturating_sub(1),
                        "compare-right" => {
                            p.compare_column = (p.compare_column + 1)
                                .min(comparison.facet.columns.labels.len().saturating_sub(1))
                        },
                        "compare-up" => p.compare_row = p.compare_row.saturating_sub(1),
                        _ => {
                            p.compare_row = (p.compare_row + 1).min(
                                comparison
                                    .facet
                                    .rows
                                    .as_ref()
                                    .map_or(1, |axis| axis.labels.len())
                                    .saturating_sub(1),
                            )
                        },
                    }
                }
            },
            "undo-save" | "redo-save" => {
                let app = self.app.as_mut().ok_or("Local graph is busy")?;
                let back = action == "undo-save";
                let reverted = if back {
                    app.host
                        .undo_now(graphshell::product::PROJECTION_EDITOR_VIA)
                } else {
                    app.host
                        .redo_now(graphshell::product::PROJECTION_EDITOR_VIA)
                }
                .map_err(|e| e.to_string())?;
                if let Some(reverted) = reverted {
                    let done = if back { "Undid save" } else { "Redid save" };
                    p.status = match app
                        .host
                        .saved_projection(&p.editor.draft().id)
                        .map_err(|e| e.to_string())?
                    {
                        Some(snapshot) => {
                            p.editor
                                .load_stored(draft_from_definition(&snapshot.definition));
                            p.selected = snapshot.selected_occurrence;
                            p.refresh();
                            p.sync_fields();
                            format!("{done} · {}", snapshot.definition.label)
                        },
                        None => {
                            p.editor.forget_saved();
                            format!("{done} · nothing stored for {}", p.editor.draft().id)
                        },
                    };
                    if let Some(kept) = graphshell::product::kept_summary(&reverted.kept) {
                        p.status.push_str(&format!(" · {kept}"));
                    }
                    self.persist_operation();
                } else {
                    p.status = format!("No save to {}", if back { "undo" } else { "redo" });
                }
            },
            "save" => {
                if p.dataset.is_some() && p.compiled.is_none() {
                    return Err(format!("Cannot execute: {}", p.status));
                }
                let snapshot = if let Some(dataset) = &p.dataset {
                    snapshot_editor(&p.editor, dataset, p.selected.as_deref())?
                } else {
                    ProjectionSnapshot {
                        definition: p
                            .editor
                            .draft()
                            .to_definition()
                            .map_err(|e| format!("Invalid: {e:?}"))?,
                        selected_occurrence: None,
                    }
                };
                self.app
                    .as_mut()
                    .ok_or("Local graph is busy")?
                    .host
                    .save_projection(&snapshot)
                    .map_err(|e| e.to_string())?;
                p.pending_save = Some(PendingSave::sent(p.dataset.as_ref(), p.generation));
                self.persist_operation();
            },
            "reopen" => {
                let snapshot = self
                    .app
                    .as_ref()
                    .ok_or("Local graph is busy")?
                    .host
                    .saved_projection(&p.editor.draft().id)
                    .map_err(|e| e.to_string())?
                    .ok_or("No saved projection")?;
                if let Some(dataset) = &p.dataset {
                    let compiled = graphshell::projection_compile::practice_compiler()
                        .compile_snapshot(&snapshot, dataset)
                        .map_err(|e| format!("Cannot reopen: {e:?}"))?;
                    let dynamics = snapshot
                        .definition
                        .dynamics
                        .as_ref()
                        .map(|slot| {
                            ProjectionDynamics::new(&snapshot.definition, &compiled, slot)
                                .map_err(|error| format!("Cannot reopen: {error}"))
                        })
                        .transpose()?;
                    p.compiled = Some(compiled);
                    p.dynamics = dynamics;
                    p.solves += 1;
                }
                p.editor
                    .load_stored(draft_from_definition(&snapshot.definition));
                p.selected = snapshot.selected_occurrence;
                p.refresh_comparison();
                p.sync_fields();
                p.status = if p.dataset.is_some() {
                    "Reopened executable projection".into()
                } else {
                    format!("Reloaded · {}", p.editor.draft().id)
                };
            },
            _ => return Err(format!("Unknown projection action: {action}")),
        }
        Ok(())
    }
}
