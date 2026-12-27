use super::*;

pub(in crate::web_tree) fn section(page: &TreePage) -> Child {
    let Some(product) = &page.product else {
        return Box::new(el("div", ()));
    };
    let mut children: Vec<Child> = vec![Box::new(disclosure_trigger(
        "Projection editor",
        product.projection.open,
        |page: &mut TreePage| {
            if let Some(product) = &mut page.product {
                product.projection.open = !product.projection.open;
            }
        },
    ))];
    if product.projection.open {
        children.push(action_button("Load practice set", "load"));
    }
    Box::new(el("section", children).attr("aria-label", "Projection editor"))
}
fn action_button(label: &'static str, action: &'static str) -> Child {
    action_button_state(label, action, true)
}
fn action_button_state(label: &'static str, action: &'static str, enabled: bool) -> Child {
    let mut control = button(label, move |page: &mut TreePage, _| {
        if let Some(product) = &mut page.product {
            if let Err(error) = product.projection_action(action) {
                product.projection.status = format!(
                    "{} failed · {error}",
                    if action == "save" { "Save" } else { "Action" }
                );
            }
        }
    });
    if !enabled {
        control = control.attr("disabled", "");
    }
    Box::new(control)
}

pub(in crate::web_tree) fn editor(page: &TreePage) -> Option<Child> {
    let product = page.product.as_ref()?;
    let p = &product.projection;
    if !p.open {
        return None;
    }
    let stores = !product.following();
    let mut children: Vec<Child> = vec![
        Box::new(el("h2", "Projection editor")),
        Box::new(status_note_labelled(
            "",
            "Projection status",
            p.status.clone(),
        )),
    ];
    #[cfg(feature = "applets")]
    if page.shared.applet.borrow().show_workspace {
        children.push(Box::new(button("Capsule library", |page: &mut TreePage, _| {
            page.shared.applet.borrow_mut().show_workspace = false;
        })));
    }
    let panels = ProjectionPanel::ALL;
    let items: Vec<TabItem> = panels
        .iter()
        .map(|panel| TabItem::new(panel.label()).with_key(panel.label().to_lowercase()))
        .collect();
    let selected = panels
        .iter()
        .position(|panel| *panel == p.editor.panel())
        .unwrap_or(0);
    children.push(Box::new(tab_bar_view::<
        TreePage,
        (),
        (),
        _,
        fn(&mut TreePage, usize) -> (),
    >(
        TabBar::new(&items, selected)
            .with_label("Projection panels")
            .with_names(TabBarNames {
                key_alias: Some("data-projection-panel"),
                ..TabBarNames::default()
            }),
        move |page: &mut TreePage, index: usize| {
            if let (Some(product), Some(panel)) = (&mut page.product, panels.get(index)) {
                product.projection.editor.select_panel(*panel);
            }
        },
        None,
    )));
    for (index, (field, label, panel)) in FIELDS.iter().enumerate() {
        if *panel != p.editor.panel() {
            continue;
        }
        let label = *label;
        let field = *field;
        children.push(Box::new(el(
            "label",
            (
                label,
                lens(
                    move |input: &mut TextInput| {
                        text_field_typed(input)
                            .attr("aria-label", label)
                            .attr("data-projection-field", field)
                    },
                    move |page: &mut TreePage| {
                        &mut page.product.as_mut().expect("projection").projection.inputs[index]
                    },
                ),
            ),
        )));
    }
    if p.editor.panel() == ProjectionPanel::Interaction {
        children.push(partition_zoom::interaction(p));
        children.push(contexts::author(p));
    }
    if p.editor.panel() == ProjectionPanel::Arrangement {
        children.push(Box::new(
            el("div", options::rows(p))
                .attr("role", "group")
                .attr("aria-label", "Arrangement options"),
        ));
    }
    children.push(Box::new(status_note_labelled(
        "",
        "Projection preview",
        format!(
            "{} · {}",
            p.editor.draft().appearance.title,
            p.editor.draft().arrangement.kind
        ),
    )));
    children.push(Box::new(status_note_labelled(
        "",
        "Projection saved state",
        if p.editor.is_dirty() {
            "Unsaved changes"
        } else {
            "No unsaved changes"
        },
    )));
    if !stores {
        children.push(Box::new(el("p", super::super::follow::VIEW_ONLY)));
    }
    for (label, action) in [
        ("Undo projection", "undo"),
        ("Redo projection", "redo"),
        ("Save projection", "save"),
        ("Reopen projection", "reopen"),
        ("Undo save", "undo-save"),
        ("Redo save", "redo-save"),
        ("Compare arrangements", "compare"),
        ("Compare dynamics", "compare-dynamics"),
        ("Pause or resume preview", "motion"),
        ("Earlier arrangements", "compare-left"),
        ("Later arrangements", "compare-right"),
        ("Earlier comparison rows", "compare-up"),
        ("Later comparison rows", "compare-down"),
        ("Projection: grid", "grid"),
        ("Projection: order by tempo", "scatter"),
    ]
    .into_iter()
    .filter(|(_, action)| stores || !matches!(*action, "save" | "undo-save" | "redo-save"))
    {
        children.push(action_button_state(
            label,
            action,
            match action {
                "undo" => p.editor.can_undo(),
                "redo" => p.editor.can_redo(),
                _ => true,
            },
        ));
    }
    children.push(scene_marks::axis_controls(page, p));
    if let Some(comparison) = comparison::view(p, (page.size.0 as f32 - 420.0).max(280.0)) {
        children.push(comparison);
    }
    if let (Some(compiled), Some(dataset)) = (&p.compiled, &p.dataset) {
        let mut spatial: Vec<Child> = Vec::new();
        let mut list: Vec<Child> = Vec::new();
        let scene = p
            .dynamics
            .as_ref()
            .map_or(&compiled.scene, ProjectionDynamics::scene);
        let bounds = scene.bounds;
        let crystal = matches!(compiled.score.arrangement, sceno::Arrangement::Crystal(_));
        let subdivision = matches!(
            compiled.score.arrangement,
            sceno::Arrangement::Mosaic(_)
                | sceno::Arrangement::Partition(_)
                | sceno::Arrangement::Crystal(_)
        );
        let width = (page.size.0 as f32 - 420.0).max(280.0);
        let mut settings = scenery::FitSettings::board(scenery::Insets::all(12.0));
        settings.align.0 = scenery::Align::Start;
        // The document scrolls vertically. Only its available width constrains the fit.
        let camera = scenery::fit_rect(
            &scenery::Camera::default(),
            sceno::Size2::new(width, bounds.size.h.max(1.0) + 24.0),
            bounds, &settings,
        ).unwrap_or_default();
        let scale = camera.zoom;
        let form = p.editor.draft().marks.field;
        let project = |point: sceno::Vec2| {
            let at = camera.to_screen(point);
            [at.x, at.y]
        };
        if let Some(outline) = scene_marks::frame_outline(scene, &project) {
            spatial.push(outline);
        }
        spatial.extend(scene_marks::fields(scene, &project, |_| form));
        if let Some(partition) = partition_zoom::view(p, compiled) {
            children.extend(partition.controls());
            spatial.extend(partition.regions(&project));
        }
        if crystal {
            children.push(crystal::controls(compiled));
        } else {
            spatial.extend(scene_marks::relations(scene, &project));
        }
        for (id, row, column) in scenomise::relation_forms::matrix_headings(scene) {
            if let Some(label) = compiled.labels.get(&id) {
                for point in [row, column] {
                    let [x, y] = project(point);
                    spatial.push(Box::new(el("span", label.clone())
                        .attr("style", format!("position:absolute;pointer-events:none;left:{x}px;top:{y}px;transform:translate(-50%,-50%);font-size:11px;"))));
                }
            }
        }
        for (index, item) in scene.items.iter().enumerate() {
            if !item.visible {
                continue;
            }
            let instance = InstanceId(index as u32);
            let Some(occurrence) = compiled.occurrence_by_instance.get(&instance) else {
                continue;
            };
            let label = compiled
                .labels
                .get(&instance)
                .cloned()
                .unwrap_or_else(|| occurrence.clone());
            let details = dataset
                .occurrences
                .iter()
                .find(|row| &row.occurrence_id == occurrence)
                .map(|row| format!("{:?}", row.values))
                .unwrap_or_default();
            let selected = p.selected.as_ref() == Some(occurrence);
            let subject = contexts::Subject::node(occurrence.clone());
            let has_context = contexts::enabled(page, p, &subject);
            for (view, output) in [("spatial", &mut spatial), ("list", &mut list)] {
                let id = occurrence.clone();
                let clicked = subject.clone();
                let assigned = view == "spatial" && subdivision;
                let assigned_card = assigned && item.representation == sceno::Representation::Card;
                let caption = if assigned_card {
                    format!("{label}\n{details}")
                } else if assigned {
                    label.clone()
                } else {
                    format!("{label} · {details}")
                };
                let mut control = button(caption, move |page: &mut TreePage, _| {
                    if let Some(product) = &mut page.product {
                        product.projection.selected = Some(id.clone());
                        product.projection.refresh();
                    }
                    if has_context {
                        contexts::select(page, &clicked);
                    }
                })
                .attr("aria-label", format!("{view} {occurrence}: {label}"))
                .attr("aria-pressed", selected.to_string())
                .attr("data-projection-view", view)
                .attr("data-projection-occurrence", occurrence.clone());
                if view == "spatial"
                    && let Some(footprint) = item.footprint.bounds()
                {
                    let Some(world) = scenery::unit::world_map(scene, instance) else { continue };
                    let rect = world.bounds_of(footprint);
                    let [x, y] = project(rect.origin);
                    let w = rect.size.w * scale;
                    let h = rect.size.h * scale;
                    output.extend(contexts::panel(page, p, Some(contexts::Anchor::Tile(occurrence, [x, y, w, h]))));
                    let mut style = format!(
                        "position:absolute;left:{x}px;top:{y}px;width:{w}px;height:{h}px;overflow:hidden;"
                    );
                    if assigned {
                        style.push_str("box-sizing:border-box;min-width:0;min-height:0;");
                        assigned_clip(&mut style, &item.footprint, footprint);
                        if assigned_card {
                            control = control.attr("data-projection-card", "");
                            style.push_str("text-align:start;white-space:pre-line;background:#38556555;box-shadow:inset 0 0 0 1px #879cab;");
                        }
                    }
                    if form == Some(scenograph::FieldForm::MemberTint)
                        && scene
                            .regions
                            .iter()
                            .any(|region| region.members.contains(&instance))
                    {
                        style.push_str("background:#31594f;");
                    }
                    if crystal {
                        style.push_str(crystal::tile_style(scene, instance));
                    }
                    control = control.attr("style", style);
                }
                if crystal && view == "spatial" {
                    output.push(crystal::tile(
                        control
                            .attr("data-crystal-tile", occurrence.clone())
                            .attr(
                                "data-crystal-pinned",
                                crystal::pinned(scene, instance).to_string(),
                            )
                            .attr(
                                "aria-keyshortcuts",
                                "ArrowUp ArrowDown ArrowLeft ArrowRight",
                            ),
                        occurrence.clone(),
                        scale,
                        has_context.then(|| subject.clone()),
                    ));
                } else if has_context {
                    output.push(contexts::interactive(control, subject.clone()));
                } else {
                    output.push(Box::new(control));
                }
            }
        }
        if crystal {
            spatial.extend(scene_marks::relations(scene, &project));
            spatial.extend(crystal::drag_preview(p, compiled, &project, scale));
        } else {
            children.extend(relation_reports(scene));
        }
        children.push(Box::new(
            el("div", spatial)
                .attr("aria-label", "Spatial projection")
                .attr(
                    "data-projection-frame",
                    scene
                        .frame
                        .as_ref()
                        .map_or("default", |f| f.spec.kind().id()),
                )
                .attr("data-projection-frame-width", bounds.size.w.to_string())
                .attr("data-projection-frame-height", bounds.size.h.to_string())
                .attr(
                    "style",
                    format!(
                        "position:relative;height:{}px;width:{}px;",
                        bounds.size.h * scale + 24.0,
                        width
                    ),
                ),
        ));
        children.push(Box::new(
            el("div", list).attr("aria-label", "Projection occurrences"),
        ));
        if crystal {
            children.extend(relation_reports(scene));
        }
        children.extend(contexts::subjects(page, p));
        children.extend(contexts::panel(page, p, None));
    }
    Some(Box::new(
        el("section", children)
            .attr("class", "tree-projection")
            .attr(
                "style",
                format!("width:{}px;", page.size.0.saturating_sub(346).max(260)),
            )
            .attr("aria-label", "Projection editor workspace"),
    ))
}

fn relation_reports(scene: &sceno::Scene) -> impl Iterator<Item = Child> + '_ {
    scene.relation_constraints.iter().map(|report| {
        let outcome = if report.honored { "Honoured" } else { "Unmet" };
        Box::new(el(
            "p",
            format!("{} · {outcome} · {}", report.constraint.id, report.reason),
        )) as Child
    })
}
