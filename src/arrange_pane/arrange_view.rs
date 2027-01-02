use super::*;

pub(super) fn arrange_view(state: &ArrangeState) -> ArrangeView {
    let choice = &state.choice;
    let mut layouts = vec![(
        FREE_LAYOUT_ID.to_string(),
        "Free (physics alone)".to_string(),
    )];
    layouts.extend(catalog_options(CANVAS_LAYOUT_STRATEGIES));
    let profile_field = state.form.field(FieldId::PhysicsProfile);
    let Control::Choice {
        options,
        current: profile,
    } = profile_field.control
    else {
        unreachable!("PhysicsProfile is a choice")
    };
    let profiles = options
        .into_iter()
        .map(|(id, label)| {
            (
                id.to_string(),
                if id == "custom" {
                    "Custom".to_string()
                } else {
                    label.to_string()
                },
            )
        })
        .collect();
    let overlay_rows = PhysicsOverlay::ALL
        .iter()
        .map(|overlay| {
            let overlay = *overlay;
            compose::live_toggle_with_key(
                state.form.field(FieldId::PhysicsOverlay(overlay)),
                &format!("overlay.{}", overlay.id()),
                move |on| ArrangeIntent::SetOverlay {
                    id: overlay.id().to_string(),
                    on,
                },
            )
        })
        .collect::<Vec<_>>();
    Box::new(
        el::<_, ArrangeState, ArrangeIntent>(
            "div",
            state.deck.view(
                "Arrange",
                |s: &mut ArrangeState| &mut s.deck,
                vec![
                    (
                        "Arrangement",
                        "layouts named seed regions minimums",
                        Box::new(el::<_, ArrangeState, ArrangeIntent>(
                            "div",
                            (
                                crate::panes::named::view(choice.named.clone(), |_, command| {
                                    ArrangeIntent::Named(command)
                                }),
                                crate::panes::minimums::view(
                                    choice.minimums.clone(),
                                    |_, change| ArrangeIntent::Minimum(change),
                                ),
                                section("Arrangement"),
                                choice_row(
                                    "arrangement",
                                    "Arrangement",
                                    layouts,
                                    &choice.layout,
                                    ArrangeIntent::SetLayout,
                                ),
                                el::<_, ArrangeState, ArrangeIntent>(
                                    "div",
                                    format!(
                                        "{} seed · {} regions",
                                        if choice.saved_seed { "Saved" } else { "Recipe" },
                                        choice.regions
                                    ),
                                )
                                .attr("role", "status"),
                                el::<_, ArrangeState, ArrangeIntent>(
                                    "div",
                                    VERBS.into_iter().map(scene_button).collect::<Vec<_>>(),
                                )
                                .attr("class", "pack-switch-row"),
                            ),
                        )),
                    ),
                    (
                        "Physics",
                        "law profile motion speed",
                        Box::new(el(
                            "div",
                            (
                                section("Physics"),
                                el::<_, ArrangeState, ArrangeIntent>(
                                    "div",
                                    choice.refusal.clone().unwrap_or_default(),
                                )
                                .attr("role", "status")
                                .attr("aria-live", "polite"),
                                compose::live_choice_with_key(
                                    state.form.field(FieldId::PhysicsLaw),
                                    "physics.law",
                                    ArrangeIntent::SetLaw,
                                ),
                                choice_row(
                                    "physics.profile",
                                    "Profile",
                                    profiles,
                                    profile,
                                    ArrangeIntent::ApplyProfile,
                                ),
                            ),
                        )),
                    ),
                    (
                        "Overlays",
                        "physics overlays",
                        Box::new(el("div", (section("Overlays"), overlay_rows))),
                    ),
                    (
                        "Fields",
                        "active fields",
                        Box::new(el(
                            "div",
                            (
                                section("Fields"),
                                el::<_, ArrangeState, ArrangeIntent>(
                                    "div",
                                    choice.field_summary.clone(),
                                )
                                .attr("role", "status")
                                .attr("aria-label", "Active fields"),
                            ),
                        )),
                    ),
                    (
                        "Sources",
                        "physics kind mass depth",
                        Box::new(el(
                            "div",
                            (
                                section("Sources"),
                                compose::live_choice_with_key(
                                    state.form.field(FieldId::PhysicsKind),
                                    "physics.kind-source",
                                    ArrangeIntent::SetKindSource,
                                ),
                                compose::live_choice_with_key(
                                    state.form.field(FieldId::PhysicsMass),
                                    "physics.mass-source",
                                    ArrangeIntent::SetMassSource,
                                ),
                                compose::live_choice_with_key(
                                    state.form.field(FieldId::PhysicsDepth),
                                    "physics.depth-source",
                                    ArrangeIntent::SetDepthSource,
                                ),
                            ),
                        )),
                    ),
                    (
                        "Simulation",
                        "physics roles speed",
                        Box::new(el(
                            "div",
                            (
                                compose::views(state),
                                el::<_, ArrangeState, ArrangeIntent>(
                                    "div",
                                    choice.status.clone().unwrap_or_default(),
                                )
                                .attr("role", "status")
                                .attr("aria-live", "polite")
                                .attr("aria-label", "Physics status"),
                            ),
                        )),
                    ),
                ],
            ),
        )
        .attr("class", "pane arrange-pane")
        .attr("style", crate::panes::WHOLE_SLOT),
    )
}
