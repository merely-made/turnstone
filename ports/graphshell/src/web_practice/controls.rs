use super::*;

impl PracticeHost {
    fn relations_spoken(&self) -> String {
        let label = |occurrence: &str| {
            self.compiled
                .instance_by_occurrence
                .get(occurrence)
                .and_then(|instance| self.compiled.labels.get(instance))
                .cloned()
                .unwrap_or_else(|| occurrence.to_owned())
        };
        let mut relationships: Vec<_> = self.host.relationships.iter().collect();
        relationships.sort_by(|a, b| a.id.cmp(&b.id));
        relationships
            .iter()
            .map(|relationship| {
                let outcome = self
                    .compiled
                    .scene
                    .relation_constraints
                    .iter()
                    .find(|report| report.constraint.id == relationship.id)
                    .map(|report| {
                        format!(
                            "; {}: {}",
                            if report.honored { "honoured" } else { "unmet" },
                            report.reason
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "{}: {} to {}{}",
                    relationship.label,
                    label(&relationship.from_occurrence),
                    label(&relationship.to_occurrence),
                    outcome
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    pub(crate) fn controls(&self, width: u32, height: u32) -> Vec<Control> {
        let w = width as f32;
        let narrow = width < 700;
        let mut controls = Vec::new();
        let mut add = |id: &str,
                       label: String,
                       detail: String,
                       kind: &'static str,
                       rect: [f32; 4],
                       command: Option<String>,
                       selected: bool,
                       body: Option<String>| {
            controls.push(Control {
                id: id.into(),
                face: Face {
                    label,
                    detail,
                    kind,
                    selected,
                    width: rect[2].ceil() as u32,
                    height: rect[3].ceil() as u32,
                },
                rect,
                command,
                body,
            });
        };
        add(
            "brand",
            "Graphshell / Woodshed".into(),
            String::new(),
            "quiet",
            [20.0, 12.0, w - 180.0, 36.0],
            None,
            false,
            None,
        );
        add(
            "spaces",
            "Spaces".into(),
            String::new(),
            "button",
            [w - 104.0, 12.0, 84.0, 36.0],
            Some("spaces".into()),
            self.drawer,
            None,
        );
        add(
            "title",
            "Thursday practice".into(),
            "What stays the same when the chord changes?".into(),
            "heading",
            [20.0, 57.0, w - 40.0, 70.0],
            None,
            false,
            None,
        );
        for (i, (name, view)) in [
            ("Relations", PracticeView::Relations),
            ("Compare", PracticeView::Compare),
            ("History", PracticeView::History),
        ]
        .into_iter()
        .enumerate()
        {
            add(
                &name.to_lowercase(),
                name.into(),
                String::new(),
                "button",
                [20.0 + i as f32 * 97.0, 134.0, 91.0, 36.0],
                Some(name.to_lowercase()),
                self.workspace.location().view == view,
                None,
            );
        }
        let action_y = if narrow { 178.0 } else { 134.0 };
        let action_x = if narrow { 20.0 } else { w - 350.0 };
        for (i, (id, label)) in [
            ("save", "Save"),
            ("reopen", "Reopen"),
            (
                "motion",
                if self.workspace.runtime().physics_enabled {
                    "Motion on"
                } else {
                    "Motion off"
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            add(
                id,
                label.into(),
                String::new(),
                "button",
                [action_x + i as f32 * 107.0, action_y, 101.0, 36.0],
                Some(id.into()),
                id == "motion" && self.workspace.runtime().physics_enabled,
                None,
            );
        }
        let record = self.workspace.comparison();
        let relation = record.relation();
        let selection = &self.workspace.location().selection;
        match self.workspace.location().view {
            PracticeView::Relations => {
                for occurrence in &self.host.dataset.occurrences {
                    let is_relation = occurrence.occurrence_id == relation.id;
                    let subject = if occurrence.occurrence_id == record.left.occurrence_id {
                        &record.left
                    } else {
                        &record.right
                    };
                    let label = if is_relation {
                        "Common tones".into()
                    } else {
                        subject.label.clone()
                    };
                    let detail = if is_relation {
                        tones(&record.result["shared"])
                    } else {
                        tones(
                            subject
                                .disclosed
                                .get("pitch_set")
                                .unwrap_or(&serde_json::Value::Null),
                        )
                    };
                    let Some(((x, y), size)) = self
                        .board
                        .position(&occurrence.occurrence_id)
                        .zip(self.card_sizes.get(&occurrence.occurrence_id))
                    else {
                        continue;
                    };
                    let selected = if is_relation {
                        *selection == Selection::Comparison
                    } else {
                        *selection == Selection::Occurrence(occurrence.occurrence_id.clone())
                    };
                    add(
                        &format!("object:{}", occurrence.occurrence_id),
                        label,
                        detail,
                        "card",
                        [x, y, size.0, size.1],
                        Some(if is_relation {
                            "relation".into()
                        } else {
                            format!("select:{}", occurrence.occurrence_id)
                        }),
                        selected,
                        Some(occurrence.occurrence_id.clone()),
                    );
                }
                let y = height as f32 - 173.0;
                if !self.host.relationships.is_empty() {
                    add(
                        "relations-list",
                        "Relations".into(),
                        self.relations_spoken(),
                        "quiet",
                        [20.0, y - 40.0, w - 40.0, 34.0],
                        None,
                        false,
                        None,
                    );
                }
                add(
                    "grid",
                    "Grid".into(),
                    String::new(),
                    "button",
                    [20.0, y, 75.0, 33.0],
                    Some("grid".into()),
                    self.definition.arrangement.kind == "grid.default",
                    None,
                );
                add(
                    "scatter",
                    "Scatter".into(),
                    String::new(),
                    "button",
                    [101.0, y, 88.0, 33.0],
                    Some("scatter".into()),
                    self.definition.arrangement.kind == "scatter.default",
                    None,
                );
                if width > 650 {
                    add(
                        "gesture",
                        "Drag a card; release to return it to its slot".into(),
                        String::new(),
                        "quiet",
                        [210.0, y, w - 230.0, 33.0],
                        None,
                        false,
                        None,
                    );
                }
            },
            PracticeView::Compare => {
                let mut pitches = BTreeMap::new();
                for subject in [&record.left, &record.right] {
                    for tone in subject
                        .disclosed
                        .get("pitch_set")
                        .and_then(|v| v.as_array())
                        .into_iter()
                        .flatten()
                    {
                        if let (Some(pc), Some(label)) =
                            (tone["pitch_class"].as_u64(), tone["label"].as_str())
                        {
                            pitches.insert(pc, label.to_owned());
                        }
                    }
                }
                let row_w = (w - 150.0).max(160.0) / (pitches.len().max(1) as f32);
                let top = if narrow { 246.0 } else { 228.0 };
                add(
                    "matrix-title",
                    "Pitch membership".into(),
                    "Shared tones appear in both rows".into(),
                    "text",
                    [20.0, top, w - 40.0, 54.0],
                    None,
                    false,
                    None,
                );
                for (col, (pc, label)) in pitches.iter().enumerate() {
                    let x = 134.0 + col as f32 * row_w;
                    add(
                        &format!("pitch:{pc}"),
                        label.clone(),
                        String::new(),
                        "quiet",
                        [x, top + 61.0, row_w - 4.0, 28.0],
                        None,
                        false,
                        None,
                    );
                    for (row, subject) in [&record.left, &record.right].into_iter().enumerate() {
                        let present = subject
                            .disclosed
                            .get("pitch_set")
                            .and_then(|v| v.as_array())
                            .is_some_and(|set| {
                                set.iter().any(|v| v["pitch_class"].as_u64() == Some(*pc))
                            });
                        add(
                            &format!("cell:{row}:{pc}"),
                            if present { label.clone() } else { "–".into() },
                            String::new(),
                            "button",
                            [x, top + 97.0 + row as f32 * 62.0, row_w - 4.0, 52.0],
                            Some(format!("tone:{label}")),
                            present,
                            None,
                        );
                    }
                }
                for (row, subject) in [&record.left, &record.right].into_iter().enumerate() {
                    add(
                        &format!("row:{row}"),
                        subject.label.clone(),
                        String::new(),
                        "button",
                        [20.0, top + 97.0 + row as f32 * 62.0, 108.0, 52.0],
                        Some(format!("select:{}", subject.occurrence_id)),
                        *selection == Selection::Occurrence(subject.occurrence_id.clone()),
                        None,
                    );
                }
            },
            PracticeView::History => {
                let top = if narrow { 236.0 } else { 207.0 };
                if self.workspace.history().is_empty() {
                    add(
                        "empty",
                        "Your path begins here".into(),
                        "Select an object or switch views to record a step.".into(),
                        "text",
                        [20.0, top, w - 40.0, 74.0],
                        None,
                        false,
                        None,
                    );
                }
                for (row, entry) in self
                    .workspace
                    .history()
                    .iter()
                    .skip(self.history_start)
                    .take(4)
                    .enumerate()
                {
                    let label = match &entry.location.selection {
                        Selection::Comparison => "Comparison".into(),
                        Selection::Occurrence(id) => {
                            if id == &record.left.occurrence_id {
                                record.left.label.clone()
                            } else {
                                record.right.label.clone()
                            }
                        },
                    };
                    add(
                        &format!("history:{}", entry.id),
                        format!("{} · {label}", entry.id + 1),
                        format!("{:?} · Return to this view", entry.location.view),
                        "card",
                        [20.0, top + row as f32 * 67.0, w - 40.0, 59.0],
                        Some(format!("return:{}", entry.id)),
                        false,
                        None,
                    );
                }
                add(
                    "older",
                    "Earlier".into(),
                    String::new(),
                    "button",
                    [20.0, height as f32 - 174.0, 92.0, 34.0],
                    Some("older".into()),
                    false,
                    None,
                );
                add(
                    "newer",
                    "Later".into(),
                    String::new(),
                    "button",
                    [118.0, height as f32 - 174.0, 92.0, 34.0],
                    Some("newer".into()),
                    false,
                    None,
                );
            },
        }
        let (title, detail) = match selection {
            Selection::Comparison => (
                format!("{} × {}", record.left.label, record.right.label),
                format!(
                    "Shared: {}. Different: {} → {}.",
                    tones(&record.result["shared"]),
                    tones(&record.result["left_only"]),
                    tones(&record.result["right_only"])
                ),
            ),
            Selection::Occurrence(id) => {
                let subject = if id == &record.left.occurrence_id {
                    &record.left
                } else {
                    &record.right
                };
                (
                    subject.label.clone(),
                    format!(
                        "{} · Source {}",
                        tones(
                            subject
                                .disclosed
                                .get("pitch_set")
                                .unwrap_or(&serde_json::Value::Null)
                        ),
                        subject.source.id
                    ),
                )
            },
        };
        let detail = if let Some(tone) = &self.selected_tone {
            format!("Selected pitch: {tone}. {detail}")
        } else {
            detail
        };
        add(
            "selection",
            title,
            detail,
            "text",
            [20.0, height as f32 - 131.0, w - 40.0, 77.0],
            None,
            false,
            None,
        );
        add(
            "status",
            self.status.clone(),
            String::new(),
            "quiet",
            [20.0, height as f32 - 49.0, w - 40.0, 40.0],
            None,
            false,
            None,
        );
        if self.workspace.location().view == PracticeView::Relations {
            let scale = self.scene_fit.zoom;
            for (index, relation) in self.compiled.scene.relations.iter().enumerate() {
                let Some(cell) = relation.cell_bounds() else {
                    continue;
                };
                let Some(space) = self.compiled.scene.to_world(relation.space) else {
                    continue;
                };
                let world = scenery::Affine2::from_transform(&space);
                if !world.is_usable() {
                    continue;
                }
                let cell = world.bounds_of(cell);
                let corner = self.scene_fit.to_screen(cell.origin);
                let from = &self.compiled.labels[&relation.from];
                let to = &self.compiled.labels[&relation.to];
                add(
                    &format!("matrix-cell-{index}"),
                    "●".into(),
                    format!("{from} → {to}"),
                    "matrix-cell",
                    [corner.x, corner.y, cell.size.w * scale, cell.size.h * scale],
                    None,
                    false,
                    None,
                );
            }
            for (instance, row, column) in
                scenomise::relation_forms::matrix_headings(&self.compiled.scene)
            {
                for (axis, at) in [("row", row), ("column", column)] {
                    let at = self.scene_fit.to_screen(at);
                    add(
                        &format!("matrix-{axis}-{}", instance.0),
                        self.compiled.labels[&instance].clone(),
                        String::new(),
                        "quiet",
                        [
                            at.x - 28.0 * scale,
                            at.y - 8.0 * scale,
                            56.0 * scale,
                            16.0 * scale,
                        ],
                        None,
                        false,
                        None,
                    );
                }
            }
        }
        if self.drawer {
            add(
                "space-card",
                "Thursday practice".into(),
                "Only this device · 2 source objects · 1 comparison".into(),
                "card",
                [20.0, 52.0, (w - 40.0).min(380.0), 90.0],
                Some("spaces".into()),
                true,
                None,
            );
        }
        controls
    }
}
