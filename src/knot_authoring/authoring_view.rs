// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[path = "citation_view.rs"]
mod citation_view;
pub(super) use citation_view::CitationSelection;

pub(super) fn authoring_view(state: &AuthoringState) -> AuthoringView {
    if let Some((id, label, source, context)) = &state.opened_version {
        let selected = id.clone();
        let restore_target = id.clone();
        let export_button = |label: &'static str, kind: &'static str| {
            let id = id.clone();
            button(label, move |state: &mut AuthoringState, _: PointerClick| {
                state.requests.push(AuthoringRequest::ReviewExport {
                    id: id.clone(),
                    kind,
                });
            })
        };
        let confirm_target = id.clone();
        let comparison_target = id.clone();
        return Box::new(
            el(
                "section",
                (
                    el(
                        "div",
                        (
                            el("div", label.clone()).attr("class", "knot-title"),
                            el("div", "Read-only").attr("class", "knot-status"),
                            state.checkpoint_can_release.then(|| {
                                button(
                                    "Release version",
                                    move |state: &mut AuthoringState, _: PointerClick| {
                                        state.requests.push(AuthoringRequest::ReleaseVersion {
                                            id: selected.clone(),
                                        });
                                    },
                                )
                                .attr("class", "knot-effect")
                            }),
                        ),
                    )
                    .attr("class", "knot-heading"),
                    el(
                        "div",
                        (
                            button(
                                "Return to live document",
                                |state: &mut AuthoringState, _: PointerClick| {
                                    state.opened_version = None;
                                    state.review = Default::default();
                                },
                            ),
                            button(
                                "Compare with live",
                                move |state: &mut AuthoringState, _: PointerClick| {
                                    state.requests.push(AuthoringRequest::CompareVersion {
                                        id: comparison_target.clone(),
                                    });
                                },
                            ),
                            state.review.restore_guard.as_ref().map(|_| {
                                button(
                                    "Restore to draft",
                                    move |state: &mut AuthoringState, _: PointerClick| {
                                        state.requests.push(AuthoringRequest::RestoreVersion {
                                            id: restore_target.clone(),
                                        });
                                    },
                                )
                                .attr("class", "knot-restore knot-save")
                            }),
                        ),
                    )
                    .attr("class", "knot-toolbar"),
                    state
                        .checkpoint_status
                        .as_ref()
                        .map(|status| el("div", status.clone()).attr("aria-live", "polite")),
                    el(
                        "div",
                        (
                            export_button("Export file", "file"),
                            export_button("Export TriG", "trig"),
                            export_button("Export N-Quads", "nquads"),
                            export_button("Portable with context", "portable"),
                            export_button("Exact with context", "context"),
                        ),
                    )
                    .attr("class", "knot-toolbar"),
                    state.review.export_review.as_ref().map(|(_, text, _)| {
                        el(
                            "div",
                            (
                                el("pre", text.clone()).attr("aria-label", "Review export"),
                                el(
                                    "div",
                                    (
                                        button(
                                            "Choose destination and export",
                                            move |state: &mut AuthoringState, _: PointerClick| {
                                                state.requests.push(
                                                    AuthoringRequest::WriteExport {
                                                        id: confirm_target.clone(),
                                                    },
                                                );
                                            },
                                        ),
                                        button(
                                            "Cancel export",
                                            |state: &mut AuthoringState, _: PointerClick| {
                                                state.review.export_review = None;
                                            },
                                        ),
                                    ),
                                )
                                .attr("class", "knot-toolbar"),
                            ),
                        )
                    }),
                    #[cfg(feature = "peers")]
                    group_versions::view(state),
                    state.review.kept_comparison.as_ref().map(|comparison| {
                        el("pre", comparison.clone())
                            .attr("aria-label", "Comparison with live document")
                            .attr("aria-live", "polite")
                    }),
                    el("div", "Kept source").attr("class", "knot-heading"),
                    el("pre", String::from_utf8_lossy(source).into_owned())
                        .attr("aria-label", "Kept document source"),
                    el("div", "Recorded context").attr("class", "knot-heading"),
                    el("pre", context.clone()).attr("aria-label", "Kept document context"),
                ),
            )
            .attr("class", "knot-root"),
        );
    }
    let highlights = if state.format == Some(knot_document::DocumentFormat::Markdown) {
        state.editor.markdown_highlights()
    } else {
        state.editor.highlights()
    };
    let mut styles = highlights
        .into_iter()
        .map(|span| StyleRange {
            range: span.range,
            class: format!("syntax-{:?}", span.kind).to_ascii_lowercase(),
        })
        .collect::<Vec<_>>();
    let selection = state.editor.selection();
    if selection.anchor.byte != selection.focus.byte {
        let range = selection.anchor.byte.min(selection.focus.byte)
            ..selection.anchor.byte.max(selection.focus.byte);
        // Styled fields give smaller ranges precedence. Cover syntax runs
        // inside the selection as well as the otherwise unstyled passage.
        let overlaps = styles
            .iter()
            .filter_map(|style| {
                let start = range.start.max(style.range.start);
                let end = range.end.min(style.range.end);
                (start < end).then_some(StyleRange {
                    range: start..end,
                    class: "knot-selection".into(),
                })
            })
            .collect::<Vec<_>>();
        styles.push(StyleRange {
            range,
            class: "knot-selection".into(),
        });
        styles.extend(overlaps);
    }
    let field = lens(
        move |input: &mut cambium::TextInput| styled_textarea(input, &styles),
        |state: &mut AuthoringState| state.editor.input_mut(),
    );
    let status = match state.status {
        AuthoringStatus::Unavailable => "unavailable".to_string(),
        AuthoringStatus::Revoked => "closed".to_string(),
        AuthoringStatus::Stale => "stale; reload or resolve".to_string(),
        AuthoringStatus::Saving => "saving".to_string(),
        AuthoringStatus::Resolving => "resolving".to_string(),
        AuthoringStatus::Running => "running".to_string(),
        AuthoringStatus::Reloading => "reloading".to_string(),
        AuthoringStatus::Rejected => state.detail.clone(),
        AuthoringStatus::Current if state.editor.is_dirty() => "unsaved".to_string(),
        AuthoringStatus::Current => "saved".to_string(),
    };
    let outline = state
        .editor
        .outline()
        .into_iter()
        .map(|item| {
            format!(
                "{}{}",
                "  ".repeat(item.level.saturating_sub(1) as usize),
                item.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let fold_count = state.editor.folds().len();
    let title = state
        .editor
        .source()
        .lines()
        .next()
        .unwrap_or("Knot document")
        .to_string();
    let render = |source: &str| -> Result<inker::EngineDocument, String> {
        if state.format == Some(knot_document::DocumentFormat::Markdown) {
            use inker::Engine;
            nematic::MarkdownEngine::new()
                .render(&inker::EngineInput::new("knot:preview", source))
                .map_err(|error| error.to_string())
        } else {
            KnotEditor::scratch("knot:preview", source)
                .preview()
                .map_err(|error| error.to_string())
        }
    };
    let preview = match &state.derived {
        Some(derived) => render(&derived.source)
            .map(|document| format!("{}\n\n{}", derived_status(derived), document.to_markdown()))
            .unwrap_or_else(|error| format!("Derived preview unavailable: {error}")),
        None if state.format == Some(knot_document::DocumentFormat::Markdown) => {
            render(state.editor.source())
                .map(|document| document.to_markdown())
                .unwrap_or_else(|error| format!("Preview unavailable: {error}"))
        },
        None => state
            .editor
            .preview()
            .map(|document| document.to_markdown())
            .unwrap_or_else(|error| format!("Preview unavailable: {error}")),
    };
    let heading = el::<_, AuthoringState, ()>(
        "div",
        (
            el("div", title).attr("class", "knot-title"),
            el("div", status).attr("class", "knot-status"),
        ),
    )
    .attr("class", "knot-heading");
    let toolbar = el::<_, AuthoringState, ()>(
        "div",
        (
            button(
                "Save",
                |state: &mut AuthoringState, _click: PointerClick| {
                    state.requests.push(AuthoringRequest::Save);
                },
            )
            .attr("class", "knot-save")
            .attr(
                "data-projection-instance",
                state.projection_target.0.to_string(),
            )
            .attr("data-projection-intent", EDITABLE_TEXT_SAVE_INTENT)
            // Not merely disabled: an unreachable holder has no save to
            // offer, and a button that cannot work is worse than none.
            .attr(
                "style",
                if matches!(state.status, AuthoringStatus::Unavailable) {
                    "display: none;"
                } else {
                    ""
                },
            ),
            button(
                "Resolve",
                |state: &mut AuthoringState, _click: PointerClick| {
                    if state.resolve_available {
                        state.requests.push(AuthoringRequest::Resolve);
                    }
                },
            )
            .attr("class", "knot-effect knot-resolve")
            .attr(
                "data-projection-instance",
                state.projection_target.0.to_string(),
            )
            .attr("data-projection-intent", KNOT_TRANSCLUSION_RESOLVE_INTENT)
            .attr(
                "style",
                if state.resolve_available {
                    ""
                } else {
                    "display: none;"
                },
            ),
            button("Run", |state: &mut AuthoringState, _click: PointerClick| {
                if state.run_available {
                    state.requests.push(AuthoringRequest::Run);
                }
            })
            .attr("class", "knot-effect knot-run")
            .attr(
                "data-projection-instance",
                state.projection_target.0.to_string(),
            )
            .attr("data-projection-intent", KNOT_BLOCK_RUN_INTENT)
            .attr(
                "style",
                if state.run_available {
                    ""
                } else {
                    "display: none;"
                },
            ),
            button(
                "Reload",
                |state: &mut AuthoringState, _click: PointerClick| {
                    state.requests.push(AuthoringRequest::Reload);
                },
            )
            .attr("class", "knot-reload"),
            state.checkpoint_enabled.then(|| {
                button(
                    "Keep version",
                    |state: &mut AuthoringState, _: PointerClick| {
                        state.requests.push(AuthoringRequest::KeepVersion);
                    },
                )
                .attr("class", "knot-keep-version")
            }),
            state.checkpoint_enabled.then(|| {
                button(
                    "Version history",
                    |state: &mut AuthoringState, _: PointerClick| {
                        state.requests.push(AuthoringRequest::ListVersions);
                    },
                )
                .attr("class", "knot-version-history")
            }),
        ),
    )
    .attr("class", "knot-toolbar");
    let intent_receipt = state.last_intent.as_ref().map(|receipt| {
        el::<_, AuthoringState, ()>("div", receipt.line())
            .attr("class", "knot-intent-receipt")
            .attr("data-projection-instance", receipt.target.0.to_string())
            .attr("data-projection-intent", receipt.intent.clone())
            .attr("data-intent-result", receipt.result_word())
    });
    let citations = citation_view::view(state);
    let versions = state.kept_versions.as_ref().map(|entries| {
        let rows: Vec<AuthoringView> = entries
            .iter()
            .map(|(id, label)| {
                let request = AuthoringRequest::OpenVersion {
                    id: id.clone(),
                    label: label.clone(),
                };
                Box::new(button(
                    format!("Open kept version: {label}"),
                    move |state: &mut AuthoringState, _: PointerClick| {
                        state.requests.push(request.clone());
                    },
                )) as AuthoringView
            })
            .collect();
        el(
            "div",
            (
                entries.is_empty().then(|| el("div", "No kept versions")),
                rows,
                button(
                    "Close version history",
                    |state: &mut AuthoringState, _: PointerClick| state.kept_versions = None,
                ),
            ),
        )
    });
    let editor = el::<_, AuthoringState, ()>("div", field)
        .attr("class", "knot-editor-wrap")
        .attr("data-knot-source", "");
    let readout = el::<_, AuthoringState, ()>(
        "div",
        format!("Outline\n{outline}\n\nFolds: {fold_count}\n\nPreview\n{preview}"),
    )
    .attr("class", "knot-readout");
    Box::new(
        el::<_, AuthoringState, ()>(
            "div",
            (
                heading,
                toolbar,
                state
                    .checkpoint_status
                    .as_ref()
                    .map(|status| el("div", status.clone()).attr("aria-live", "polite")),
                review_view::view(state),
                #[cfg(feature = "peers")]
                state
                    .checkpoint_enabled
                    .then(|| group_versions::view(state)),
                versions,
                intent_receipt,
                citations,
                el("div", (editor, readout)).attr("class", "knot-body"),
            ),
        )
        .attr("class", "knot-root")
        .attr(
            "style",
            format!("width: {}px; height: {}px;", state.width, state.height),
        ),
    )
}
