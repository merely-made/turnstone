use super::*;

pub fn recompute_suggestions_with_limit(
    state: &mut OmnibarState,
    canvas: &Canvas,
    pages: &mut PageSearch,
    actions: &[(String, crate::action::Action)],
    recall: &[crate::action::RecallHit],
    row_limit: usize,
) {
    state.suggestions.clear();

    if let OmnibarMode::SmolwebInput(input) = &state.mode {
        state
            .suggestions
            .push(Suggestion::Prompt(if input.sensitive {
                format!(
                    "Sensitive input \u{00b7} {} \u{00b7} Enter to submit",
                    input.prompt
                )
            } else {
                format!("{} \u{00b7} Enter to submit", input.prompt)
            }));
        state.selected = 0;
        return;
    }

    if let OmnibarMode::SmolwebSubmission(submission) = &state.mode {
        let prompt = match submission.stage {
            SmolwebSubmissionStage::Body => match &submission.file_name {
                Some(name) => format!("Body from {name} · Enter to continue or drop another file"),
                None => "Type the submission body, or drop a file · Enter to continue".to_string(),
            },
            SmolwebSubmissionStage::Mime => {
                "MIME type · edit the suggested value · Enter to continue".to_string()
            },
            SmolwebSubmissionStage::Token => {
                "Optional Titan token · input is hidden · Enter to continue".to_string()
            },
            SmolwebSubmissionStage::Confirm => format!(
                "Send {} bytes to {} · type send and press Enter",
                submission.body.len(),
                submission.target
            ),
        };
        state.suggestions.push(Suggestion::Prompt(prompt));
        state.selected = 0;
        return;
    }

    if let OmnibarMode::MicronForm(prompt) = &state.mode {
        let message = match prompt.stage {
            MicronFormStage::Action => {
                let labels = prompt
                    .form
                    .actions()
                    .iter()
                    .enumerate()
                    .map(|(index, action)| format!("{}: {}", index + 1, action.label))
                    .collect::<Vec<_>>()
                    .join(" · ");
                format!("Choose submit action ({labels})")
            },
            MicronFormStage::Field(index) => match prompt.form.fields().get(index) {
                Some(field) if field.masked() => {
                    format!("{} · input is hidden · Enter to continue", field.name())
                },
                Some(field) => match &field.kind {
                    nematic::micron::syntax::FieldKind::Checkbox { .. } => {
                        format!(
                            "{} = {} · use on or off · Enter to continue",
                            field.name(),
                            field.value()
                        )
                    },
                    nematic::micron::syntax::FieldKind::Radio { .. } => {
                        format!(
                            "{} = {} · use on to select (clears its peer) or off · Enter to continue",
                            field.name(),
                            field.value()
                        )
                    },
                    nematic::micron::syntax::FieldKind::Text {
                        rows: Some(rows), ..
                    } if *rows > 1 => {
                        format!(
                            "{} · paste multiline text if needed · Enter to continue",
                            field.name()
                        )
                    },
                    _ => format!("{} · Enter to continue", field.name()),
                },
                None => "Micron form is invalid".to_string(),
            },
            MicronFormStage::Confirm => {
                let label = prompt
                    .form
                    .actions()
                    .get(prompt.action)
                    .map(|action| action.label.as_str())
                    .unwrap_or("submit");
                let target = prompt
                    .resolved_target
                    .as_deref()
                    .unwrap_or("invalid target");
                format!("{} · {target} · type send and press Enter", label)
            },
        };
        state.suggestions.push(Suggestion::Prompt(message));
        if let Some(error) = &prompt.error {
            state.suggestions.push(Suggestion::Prompt(error.clone()));
        }
        state.selected = 0;
        return;
    }

    if let OmnibarMode::SmolwebSubmissionResult(result) = &state.mode {
        state.suggestions.push(Suggestion::Prompt(format!(
            "{} · {} · Enter to close",
            result.target, result.message
        )));
        state.selected = 0;
        return;
    }

    if let OmnibarMode::GeminiIdentity(input) = &state.mode {
        let origin = crate::gemini_identity::capsule_origin(&input.identity_url)
            .unwrap_or_else(|_| "this Gemini capsule".to_string());
        state.suggestions.push(Suggestion::Prompt(format!(
            "Client identity for {origin} \u{00b7} {}", input.prompt
        )));
        state.suggestions.extend([
            Suggestion::Act {
                label: "Use this capsule's login or create one".into(),
                action: crate::action::Action::OmnibarCommit,
            },
            Suggestion::Act {
                label: "Import a certificate and private key from another program…".into(),
                action: crate::action::Action::ImportGeminiLogin,
            },
        ]);
        state.selected = 1;
        return;
    }

    if let OmnibarMode::GeminiLogin(input) = &state.mode {
        state.suggestions = input.rows();
        state.selected = state.suggestions.iter().position(|row| matches!(row, Suggestion::Act { .. })).unwrap_or(0);
        return;
    }

    if let OmnibarMode::GeminiTrust(input) = &state.mode {
        state.suggestions.extend([
            Suggestion::Prompt(format!("Certificate changed for {}", input.target)),
            Suggestion::Prompt(format!("Pinned: {}", input.pinned)),
            Suggestion::Prompt(format!("Presented: {}", input.seen)),
            Suggestion::Prompt("Type trust and press Enter to replace the pin".to_string()),
        ]);
        state.selected = 0;
        return;
    }

    if state.unedited {
        state.selected = 0;
        return;
    }

    let command = state.command_query().map(|query| query.trim().to_lowercase());
    let text = state.input.text().trim();

    if let Some(needle) = command {
        state.suggestions.extend(
            actions
                .iter()
                .cloned()
                .filter(|(label, _)| needle.is_empty() || label.to_lowercase().contains(&needle))
                .map(|(label, action)| Suggestion::Act { label, action }),
        );
        if state.suggestions.is_empty() {
            state
                .suggestions
                .push(Suggestion::Hint("no matching action"));
        }
        state.suggestions.truncate(row_limit.max(1));
        state.selected = state.selected.min(state.suggestions.len() - 1);
        return;
    }

    if text.is_empty() {
        state
            .suggestions
            .push(Suggestion::Hint("type an address, or > for actions"));
        state.selected = 0;
        return;
    }

    let web = state.web.as_ref().map(|lane| (lane.leads, lane.row(text)));
    let from_page = state.page.is_some() || state.new_tile;
    let seats = row_limit;
    let row_limit = seats.saturating_sub(usize::from(web.is_some())).max(1);

    let needle = text.to_lowercase();
    let graph = canvas.graph();
    state.suggestions.extend(
        pages
            .recent_matches(graph, &needle, MAX_NODE_MATCHES)
            .into_iter()
            .filter_map(|page| {
                let node = graph.get_node(page)?;
                Some(Suggestion::Node {
                    id: node.id,
                    url: node.url().to_string(),
                    label: graph.node_display_label(page),
                    host: page_search::host_of(node.url()),
                })
            }),
    );

    if let Some(url) = normalize_address(text) {
        state.suggestions.push(Suggestion::Go { url });
    }

    let shown: Vec<String> = state
        .suggestions
        .iter()
        .filter_map(|s| match s {
            Suggestion::Node { url, .. } | Suggestion::Go { url } => Some(url.clone()),
            _ => None,
        })
        .collect();
    let recall_rows: Vec<Suggestion> = recall
        .iter()
        .filter(|hit| !shown.contains(&hit.url))
        .map(|hit| Suggestion::Recall {
            url: hit.url.clone(),
            title: hit.title.clone(),
            at_ms: hit.at_ms,
        })
        .collect();
    if !recall_rows.is_empty() {
        let go_row = matches!(state.suggestions.last(), Some(Suggestion::Go { .. }))
            .then(|| state.suggestions.pop())
            .flatten();
        let footing = recall_rows.len().min((row_limit / 3).max(1));
        let node_budget = row_limit
            .saturating_sub(footing + usize::from(go_row.is_some()))
            .max(1);
        state.suggestions.truncate(node_budget);
        state.suggestions.extend(go_row);
        state.suggestions.extend(recall_rows);
    }

    state.suggestions.truncate(row_limit);
    let go = state
        .suggestions
        .iter()
        .position(|row| matches!(row, Suggestion::Go { .. }));
    if let (true, Some(at)) = (from_page, go) {
        let row = state.suggestions.remove(at);
        state.suggestions.insert(0, row);
    }
    match web {
        Some((true, row)) if go.is_none() => state.suggestions.insert(0, row),
        Some((_, row)) => state.suggestions.push(row),
        None => {},
    }
    if state.suggestions.is_empty() {
        state
            .suggestions
            .push(Suggestion::Hint("no matching nodes; enter an address"));
    }
    state.suggestions.truncate(seats.max(1));
    state.selected = state.selected.min(state.suggestions.len() - 1);
}
