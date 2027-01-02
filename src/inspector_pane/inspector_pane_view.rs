use super::*;

pub(super) fn inspector_pane_view(state: &InspectorState) -> InspectorView {
    let mut record_actions: Vec<InspectorView> = Vec::new();
    if let Some((source, admission, actions)) = &state.actions {
        for offer in &actions.offers {
            let explanation = offer.explanation.clone();
            let (source, admission, target, offer) =
                (*source, *admission, actions.target.clone(), offer.clone());
            let offer_id = offer.id.clone();
            record_actions.push(Box::new(
                button(offer.label.clone(), move |state: &mut InspectorState, _| {
                    state.action_inputs = offer.fields.iter().map(|_| TextInput::new("")).collect();
                    state.action_choices = vec![None; offer.fields.len()];
                    state.action_status.clear();
                    state.action_draft = Some((source, admission, target.clone(), offer.clone()));
                    None::<InspectorIntent>
                })
                .attr("title", explanation)
                .attr("data-inspector-action-offer", offer_id)
                .attr("class", "shell-control"),
            ));
        }
    }
    if let Some((source, admission, target, offer)) = &state.action_draft {
        record_actions.push(Box::new(el("p", offer.explanation.clone())));
        for (index, field) in offer.fields.iter().enumerate() {
            let label = field.label.clone();
            if !field.description.is_empty() {
                record_actions.push(Box::new(el("p", field.description.clone())));
            }
            match &field.input {
                cambium::SurfaceActionInput::Text { .. } => {
                    record_actions.push(Box::new(el(
                        "label",
                        (
                            label.clone(),
                            map_message_result(
                                lens(
                                    move |input: &mut TextInput| {
                                        text_field_typed(input)
                                            .attr("aria-label", label.clone())
                                            .attr(
                                                "style",
                                                format!(
                                                    "{}display:block;box-sizing:border-box;width:100%;min-height:28px;padding:4px;border:1px solid #6d7783;background:var(--tabard-color-surface, #22262c);",
                                                    cambium::SINGLE_LINE_FIELD_STYLE
                                                ),
                                            )
                                    },
                                    move |state: &mut InspectorState| {
                                        &mut state.action_inputs[index]
                                    },
                                ),
                                |_state, message| match message {
                                    cambium::MessageResult::Action(())
                                    | cambium::MessageResult::Nop => {
                                        cambium::MessageResult::<InspectorIntent>::Nop
                                    },
                                    cambium::MessageResult::RequestRebuild => {
                                        cambium::MessageResult::RequestRebuild
                                    },
                                    cambium::MessageResult::Stale => cambium::MessageResult::Stale,
                                },
                            ),
                        ),
                    )));
                },
                cambium::SurfaceActionInput::Choice(choices) => {
                    let mut buttons: Vec<InspectorView> = Vec::new();
                    for choice in choices {
                        let value = choice.value.clone();
                        buttons.push(Box::new(
                            button(
                                choice.label.clone(),
                                move |state: &mut InspectorState, _| {
                                    state.action_choices[index] = Some(value.clone());
                                    None::<InspectorIntent>
                                },
                            )
                            .attr(
                                "aria-pressed",
                                (state.action_choices[index].as_ref() == Some(&choice.value))
                                    .to_string(),
                            ),
                        ));
                    }
                    record_actions.push(Box::new(el("fieldset", (el("legend", label), buttons))));
                },
            }
        }
        let (source, admission, target, offer) =
            (*source, *admission, target.clone(), offer.clone());
        let submit_id = offer.id.clone();
        record_actions.push(Box::new(
            button(
                offer.submit_label.clone(),
                move |state: &mut InspectorState, _| {
                    let mut values = Vec::new();
                    for (index, field) in offer.fields.iter().enumerate() {
                        let value = match &field.input {
                            cambium::SurfaceActionInput::Text { .. } => {
                                Some(state.action_inputs[index].text().to_string())
                            },
                            cambium::SurfaceActionInput::Choice(_) => {
                                state.action_choices[index].clone()
                            },
                        };
                        if let Some(value) = value {
                            values.push((field.name.clone(), value));
                        }
                    }
                    Some(InspectorIntent::RecordAction {
                        source,
                        admission,
                        submission: cambium::SurfaceActionSubmission {
                            target: target.clone(),
                            action: offer.id.clone(),
                            values,
                        },
                    })
                },
            )
            .attr("data-inspector-action-submit", submit_id)
            .attr("class", "shell-control"),
        ));
        record_actions.push(Box::new(
            button("Cancel", |state: &mut InspectorState, _| {
                state.action_draft = None;
                state.action_status.clear();
                None::<InspectorIntent>
            })
            .attr("class", "shell-control"),
        ));
    }
    record_actions.push(Box::new(
        el("p", state.action_status.clone()).attr("role", "status"),
    ));
    let is_collapsible_empty = |k: &str, v: &str| {
        v.trim().eq_ignore_ascii_case("none") && !matches!(k, "Focused node" | "Content state")
    };
    let hidden_empty: usize = state
        .sections
        .iter()
        .flat_map(|s| s.rows.iter())
        .filter(|(k, v)| is_collapsible_empty(k, v))
        .count();
    let sections: Vec<DetailSection> = state
        .sections
        .iter()
        .filter_map(|s| {
            let rows: Vec<DetailRow> = s
                .rows
                .iter()
                .filter(|(k, v)| state.show_empty_fields || !is_collapsible_empty(k, v))
                .map(|(k, v)| DetailRow::new(k.clone(), v.clone()))
                .collect();
            (!rows.is_empty() || s.rows.is_empty())
                .then(|| DetailSection::new(s.title.clone(), rows))
        })
        .collect();
    let clip_label = match (&state.clip_target, state.clip_offer.is_some()) {
        (Some(target), true) => format!(
            "Clip {} to {target}",
            if state.saved_passage {
                "saved passage"
            } else {
                "document"
            }
        ),
        (None, _) => "Clip passage".into(),
        (Some(_), false) => "Clip unavailable; see status below".into(),
    };
    let clip_status =
        el::<_, InspectorState, InspectorIntent>("div", format!("Passage: {}", state.clip_status))
            .attr("class", "detail-value");
    let offered_clip = state.clip_offer;
    let clip_button = button(
        clip_label,
        move |state: &mut InspectorState, _click: PointerClick| {
            state
                .clip_target
                .as_ref()
                .and(offered_clip)
                .map(|offer| InspectorIntent::ClipToKnot { offer })
        },
    )
    .attr(
        "class",
        if state.clip_target.is_some() && state.clip_offer.is_some() {
            "list-row action"
        } else {
            "list-row muted"
        },
    )
    .attr(
        "aria-disabled",
        if state.clip_target.is_some() && state.clip_offer.is_some() {
            "false"
        } else {
            "true"
        },
    )
    .attr("style", "white-space: normal; overflow-wrap: anywhere;");
    let source_target = state.source_target.clone();
    let source_label = source_target
        .as_ref()
        .map_or("Save source and keep", |target| target.keep_label());
    let source_button = button(
        source_label,
        move |_state: &mut InspectorState, _click: PointerClick| {
            source_target
                .clone()
                .map(|target| InspectorIntent::CaptureSourceDocument { target })
        },
    )
    .attr(
        "class",
        if state.source_target.is_some() {
            "list-row action"
        } else {
            "list-row muted"
        },
    )
    .attr(
        "aria-disabled",
        if state.source_target.is_some() {
            "false"
        } else {
            "true"
        },
    );
    let source_status = el::<_, InspectorState, InspectorIntent>(
        "div",
        format!(
            "Source save: {}{}",
            state.source_status, state.source_unavailable
        ),
    )
    .attr("class", "detail-value")
    .attr("style", "white-space: normal; overflow-wrap: anywhere;");
    let identity_source = state.identity_source.clone();
    let keep_documents = state.identity_keep_documents;
    let inspect_identity = button(
        "Inspect identity",
        move |_state: &mut InspectorState, _click: PointerClick| {
            identity_source
                .clone()
                .map(|source| InspectorIntent::InspectIdentity {
                    source,
                    keep_documents,
                })
        },
    )
    .attr(
        "class",
        if state.identity_source.is_some() {
            "list-row action"
        } else {
            "list-row muted"
        },
    )
    .attr(
        "aria-disabled",
        if state.identity_source.is_some() {
            "false"
        } else {
            "true"
        },
    );
    let keep_identity_documents = button(
        format!(
            "Keep identity documents: {}",
            if state.identity_keep_documents {
                "yes"
            } else {
                "no"
            }
        ),
        |state: &mut InspectorState, _click: PointerClick| {
            state.identity_keep_documents = !state.identity_keep_documents;
            None::<InspectorIntent>
        },
    )
    .attr(
        "style",
        if state.identity_source.is_some() {
            ""
        } else {
            "display:none;"
        },
    )
    .attr(
        "aria-pressed",
        if state.identity_keep_documents {
            "true"
        } else {
            "false"
        },
    );
    let identity_status = el::<_, InspectorState, InspectorIntent>(
        "div",
        state.identity_report.as_ref().map_or_else(
            || "Identity: no check yet".to_string(),
            |report| {
                let mode = if report.offline { "Offline recheck · " } else { "Network check · " };
                let mut rows = vec![format!("Identity: {mode}{}", report.summary)];
                for pair in &report.pairs {
                    rows.push(format!(
                        "Page claim: {} ↔ {} · claim: {} · DID: {} · controller: {} · WebID profile: {} · reciprocal link: {} · controller input: {} · profile input: {}",
                        pair.pair.did,
                        pair.pair.webid,
                        pair.claim_status,
                        pair.did_status,
                        pair.controller_status,
                        pair.profile_status,
                        pair.reciprocal_status,
                        pair.controller_input_status,
                        pair.profile_input_status,
                    ));
                }
                rows.join("\n")
            },
        ),
    )
    .attr("class", "detail-value")
    .attr("style", "white-space: pre-wrap; overflow-wrap: anywhere;");
    let viewer_options = state.viewer_options.clone();
    let viewer = map_message_result(
        lens(
            move |radio: &mut RadioGroup| {
                radio_options(radio, &viewer_radio_options(&viewer_options))
            },
            |state: &mut InspectorState| &mut state.radio,
        ),
        |_state, message| match message {
            cambium::MessageResult::Action(()) | cambium::MessageResult::Nop => {
                cambium::MessageResult::<InspectorIntent>::Nop
            },
            cambium::MessageResult::RequestRebuild => cambium::MessageResult::RequestRebuild,
            cambium::MessageResult::Stale => cambium::MessageResult::Stale,
        },
    );
    let current_viewer = state
        .viewer_options
        .get(state.radio.selected)
        .map(|option| option.label.as_str())
        .unwrap_or("Unavailable saved viewer");
    Box::new(
        el::<_, InspectorState, InspectorIntent>(
            "div",
            state.deck.view(
                "Inspect",
                |s: &mut InspectorState| &mut s.deck,
                vec![
                    (
                        "Binding",
                        "source follow pin",
                        Box::new(crate::pane_binding::binding_view(
                            &state.binding,
                            |state: &mut InspectorState| &mut state.binding,
                            InspectorIntent::Binding,
                        )),
                    ),
                    (
                        "Viewer",
                        "open change renderer",
                        Box::new(el(
                            "div",
                            (
                                button(
                                    format!("Viewer: {current_viewer}"),
                                    |state: &mut InspectorState, _| {
                                        state.viewer_expanded = !state.viewer_expanded;
                                        None::<InspectorIntent>
                                    },
                                )
                                .attr("aria-label", "Change viewer")
                                .attr(
                                    "aria-expanded",
                                    if state.viewer_expanded {
                                        "true"
                                    } else {
                                        "false"
                                    },
                                )
                                .attr("class", "shell-control"),
                                el("div", viewer).attr(
                                    "style",
                                    if state.viewer_expanded {
                                        ""
                                    } else {
                                        "display:none;"
                                    },
                                ),
                            ),
                        )),
                    ),
                    (
                        "Source",
                        "save capture identity documents",
                        Box::new(el(
                            "div",
                            (
                                source_button,
                                source_status,
                                el("div", (inspect_identity, keep_identity_documents)).attr(
                                    "style",
                                    if state.identity_source.is_some() {
                                        "display:flex;flex-wrap:wrap;gap:4px;"
                                    } else {
                                        "display:none;"
                                    },
                                ),
                                identity_status,
                            ),
                        )),
                    ),
                    (
                        "Linked pages",
                        "connections",
                        Box::new(el(
                            "div",
                            state.linked_pages.as_ref().map(|pages| {
                                linked_pages_view(
                                    pages,
                                    state.linked_pages_start,
                                    state.connection_question,
                                )
                            }),
                        )),
                    ),
                    (
                        "Record actions",
                        "commands",
                        Box::new(
                            el("section", record_actions).attr("aria-label", "Record actions"),
                        ),
                    ),
                    (
                        "Details",
                        "fields metadata",
                        Box::new(el(
                            "div",
                            (
                                detail_panel(&sections),
                                (hidden_empty > 0).then(|| {
                                    let label = if state.show_empty_fields {
                                        "Hide empty fields".to_string()
                                    } else if hidden_empty == 1 {
                                        "Show 1 empty field".to_string()
                                    } else {
                                        format!("Show {hidden_empty} empty fields")
                                    };
                                    button(label, |state: &mut InspectorState, _| {
                                        state.show_empty_fields = !state.show_empty_fields;
                                        None::<InspectorIntent>
                                    })
                                    .attr("class", "shell-control")
                                    .attr(
                                        "aria-expanded",
                                        if state.show_empty_fields {
                                            "true"
                                        } else {
                                            "false"
                                        },
                                    )
                                }),
                            ),
                        )),
                    ),
                    (
                        "Research",
                        "notes clip notebook",
                        Box::new(el(
                            "div",
                            (
                                button("Research tools", |state: &mut InspectorState, _| {
                                    state.research_expanded = !state.research_expanded;
                                    None::<InspectorIntent>
                                })
                                .attr(
                                    "aria-expanded",
                                    if state.research_expanded {
                                        "true"
                                    } else {
                                        "false"
                                    },
                                )
                                .attr("class", "shell-control"),
                                el(
                                    "div",
                                    (
                                        el(
                                            "p",
                                            state
                                                .clip_target
                                                .as_ref()
                                                .map(|target| format!("Research note: {target}"))
                                                .unwrap_or_else(|| {
                                                    "Choose a research note to keep passages."
                                                        .into()
                                                }),
                                        )
                                        .attr("class", "detail-value"),
                                        el(
                                            "div",
                                            (
                                                button(
                                                    "New research note",
                                                    |_: &mut InspectorState, _| {
                                                        InspectorIntent::NewResearchNote
                                                    },
                                                ),
                                                button(
                                                    "Open research note",
                                                    |state: &mut InspectorState, _| {
                                                        state.clip_target.as_ref().map(|_| {
                                                            InspectorIntent::OpenResearchNote
                                                        })
                                                    },
                                                )
                                                .attr(
                                                    "style",
                                                    if state.clip_target.is_some() {
                                                        ""
                                                    } else {
                                                        "display:none;"
                                                    },
                                                ),
                                                {
                                                    let choice = state.note_choice.clone();
                                                    button(
                                                        choice
                                                            .as_ref()
                                                            .map(|choice| choice.use_label())
                                                            .unwrap_or_else(|| {
                                                                "Use this document as research note"
                                                                    .into()
                                                            }),
                                                        move |_: &mut InspectorState, _| {
                                                            choice.clone().map(|choice| {
                                                InspectorIntent::ChooseResearchNote { choice }
                                            })
                                                        },
                                                    )
                                                    .attr(
                                                        "style",
                                                        if state.note_choice.is_some() {
                                                            ""
                                                        } else {
                                                            "display:none;"
                                                        },
                                                    )
                                                },
                                            ),
                                        )
                                        .attr("style", "display:flex;flex-wrap:wrap;gap:4px;"),
                                        el("div", (clip_status, clip_button)).attr(
                                            "style",
                                            if state.clip_target.is_some() {
                                                ""
                                            } else {
                                                "display:none;"
                                            },
                                        ),
                                    ),
                                )
                                .attr(
                                    "style",
                                    if state.research_expanded {
                                        ""
                                    } else {
                                        "display:none;"
                                    },
                                ),
                            ),
                        )),
                    ),
                ],
            ),
        )
        .attr("class", "pane cambium-shell-panel")
        .attr("style", crate::panes::WHOLE_SLOT),
    )
}
