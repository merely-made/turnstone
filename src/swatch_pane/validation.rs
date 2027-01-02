use super::*;
use crate::saved_sources::KeptSource;
use crate::source_capture::SourceCaptureTarget;
use cambium::{DetailRow, DetailSection, ValidationEvidence, ValidationFinding};
use mere::acquire::page_claims::PageClaims;

mod source_block;
pub use source_block::SourceBlock;
pub(crate) use source_block::{SchemaBlock, diagnostic, place_name};

const MAX_PREVIEW_CLAIMS: usize = 16;

mod selection;
pub use selection::{Intent, KeptSchema, Shapes};
mod projection;
pub use projection::Projection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceTarget {
    pub(crate) source: KeptSource,
    pub(crate) report: Uuid,
    pub(crate) order: u64,
}

pub struct Response {
    pub generation: Uuid,
    pub request: Uuid,
    pub pane: crate::panes::PaneId,
    pub source: KeptSource,
    pub result: Result<Report, String>,
}

pub struct EvidenceResponse {
    pub generation: Uuid,
    pub pane: crate::panes::PaneId,
    pub target: EvidenceTarget,
    pub result: Result<(), String>,
}

pub enum Reply {
    Report(Response),
    Evidence(EvidenceResponse),
}

impl SwatchPane {
    pub(crate) fn begin_validation(&mut self, source: &KeptSource, request: Uuid) -> bool {
        let mut started = false;
        self.runner.update(|state| {
            if let Some(selection) = &mut state.neighborhood
                && selection.validation.kept.as_ref() == Some(source)
                && selection.validation.pending.is_none()
            {
                selection.validation.pending = Some(request);
                started = true;
            }
        });
        started
    }

    pub(crate) fn finish_validation(&mut self, response: Response, admitted: bool) {
        self.runner.update(|state| {
            if let Some(selection) = &mut state.neighborhood
                && selection.validation.pending == Some(response.request)
                && selection.validation.kept.as_ref() == Some(&response.source)
            {
                selection.validation.pending = None;
                if admitted {
                    if selection
                        .validation
                        .result
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .is_some_and(|report| report.retry.is_some())
                        && let Err(error) = &response.result
                    {
                        selection.validation.open_error = Some(error.clone());
                        return;
                    }
                    selection.validation.result = Some(response.result);
                    selection.validation.selected = None;
                    selection.validation.open_error = None;
                }
            }
        });
    }

    pub(crate) fn record_evidence_open(&mut self, order: u64, result: Result<(), String>) {
        self.runner.update(|state| {
            if let Some(selection) = &mut state.neighborhood {
                match result {
                    Ok(()) => {
                        selection.validation.selected = Some(order);
                        selection.validation.open_error = None;
                    },
                    Err(error) => selection.validation.open_error = Some(error),
                }
            }
        });
    }

    pub(crate) fn validation_evidence(&self, target: &EvidenceTarget) -> Option<&Report> {
        let state = &self.runner.state().neighborhood.as_ref()?.validation;
        if state.kept.as_ref() != Some(&target.source) {
            return None;
        }
        let report = state.result.as_ref()?.as_ref().ok()?;
        (target.report == report.id
            && report
                .findings
                .iter()
                .any(|entry| entry.evidence.iter().any(|item| item.id == target.order)))
        .then_some(report)
    }

    pub(crate) fn validation_is_historical(&self, source: &KeptSource) -> bool {
        self.runner
            .state()
            .neighborhood
            .as_ref()
            .is_some_and(|selection| {
                selection.validation.kept.as_ref() == Some(source)
                    && selection
                        .validation
                        .result
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .is_some_and(|report| report.historical.is_some())
            })
    }
}

pub struct FindingView {
    pub(crate) proofs: Vec<crate::trail_memory::kept_validation::original::Proof>,
    pub(crate) fields: Vec<DetailRow>,
    pub finding: ValidationFinding,
    pub evidence: Vec<ValidationEvidence<u64>>,
}

pub struct Report {
    pub(crate) entry: Uuid,
    pub(crate) execution: Option<crate::trail_memory::kept_validation::original::Execution>,
    pub(crate) retry: Option<crate::trail_memory::kept_validation::Retry>,
    pub(crate) save_error: Option<String>,
    pub id: Uuid,
    pub origin: String,
    /// The parts of the page that the findings rest on.
    pub blocks: Vec<SourceBlock>,
    pub conforms: bool,
    pub projection: Projection,
    pub historical: Option<Uuid>,
    pub revisions: Vec<RevisionChoice>,
    pub pack_label: Option<String>,
    pub diagnostics: Vec<String>,
    pub claims: Option<DetailSection>,
    pub findings: Vec<FindingView>,
    pub(crate) schema_blocks: std::collections::BTreeMap<u64, SchemaBlock>,
    pub(crate) schema_files: std::collections::BTreeSet<u64>,
}

pub struct RevisionChoice {
    pub id: Uuid,
    pub cursor: u64,
    pub shapes: String,
}

fn revision_label(choice: &RevisionChoice, all: &[RevisionChoice]) -> String {
    let mut label = format!("View saved revision {} · {}", choice.cursor, choice.shapes);
    let peers: Vec<_> = all
        .iter()
        .filter(|other| {
            other.id != choice.id && other.cursor == choice.cursor && other.shapes == choice.shapes
        })
        .collect();
    if !peers.is_empty() {
        let id = choice.id.to_string();
        let short = &id[..8];
        let suffix = if peers
            .iter()
            .any(|other| other.id.to_string().starts_with(short))
        {
            id.as_str()
        } else {
            short
        };
        label.push_str(&format!(" · {suffix}"));
    }
    label
}

#[derive(Default)]
pub(super) struct State {
    member: Option<Uuid>,
    keep: Option<SourceCaptureTarget>,
    pub(super) kept: Option<KeptSource>,
    diagnostics: Vec<String>,
    claims: Option<DetailSection>,
    has_claims: bool,
    pub(super) data: super::data_navigation::Navigation,
    capture_status: String,
    pub(super) pending: Option<Uuid>,
    pub(super) result: Option<Result<Report, String>>,
    selected: Option<u64>,
    open_error: Option<String>,
    pub(super) signature: super::signature::State,
    schema_options: Vec<(KeptSource, String)>,
    schema_selected: Vec<KeptSource>,
    show_schema_choices: bool,
}

impl State {
    pub(super) fn sync(
        &mut self,
        app: &App,
        member: Option<Uuid>,
        page: Option<&super::neighborhood::Page>,
        address: Option<&str>,
    ) {
        let kept = member.and_then(|member| app.kept_structured_source(member));
        if self.kept != kept || self.member != member {
            self.pending = None;
            self.result = None;
            self.selected = None;
            self.open_error = None;
            self.signature = super::signature::State::default();
            self.schema_selected.clear();
            self.show_schema_choices = false;
        }
        self.data
            .sync(page.and_then(|page| page.data.as_ref()), address);
        self.member = member;
        self.kept = kept;
        if let Some(page) = page
            && self
                .kept
                .as_ref()
                .is_some_and(|kept| kept.capture_hash == page.capture_hash)
        {
            self.signature.scripts.clone_from(&page.scripts);
        } else {
            self.signature.scripts.clear();
        }
        self.schema_options = self
            .kept
            .as_ref()
            .map(|current| app.schema_page_choices(current))
            .unwrap_or_default();
        self.schema_selected.retain(|selected| {
            self.schema_options
                .iter()
                .any(|(source, _)| source == selected)
        });
        let structured = page.and_then(|page| page.structured.as_ref());
        self.has_claims = structured
            .is_some_and(|input| !input.blocks.is_empty() || !input.diagnostics.is_empty());
        self.claims = structured.and_then(claim_preview);
        self.diagnostics = structured
            .into_iter()
            .flat_map(|input| &input.diagnostics)
            .map(diagnostic)
            .collect();
        let custody_ready = app.research.is_available();
        self.capture_status = if custody_ready {
            app.source_capture_status(member)
        } else {
            "Unlock the profile to keep or validate a source.".into()
        };
        self.keep = if custody_ready
            && self.has_claims
            && self.kept.is_none()
            && self.capture_status != "Saving"
        {
            member.and_then(|member| app.source_capture_target(member).ok())
        } else {
            None
        };
    }
}

pub(crate) fn claim_preview(claims: &PageClaims) -> Option<DetailSection> {
    let total: usize = claims.blocks.iter().map(|block| block.quads.len()).sum();
    if total == 0 {
        return None;
    }
    let title = if total > MAX_PREVIEW_CLAIMS {
        format!("Interpreted claims · first {MAX_PREVIEW_CLAIMS} of {total}")
    } else {
        "Interpreted claims".into()
    };
    let rows = claims
        .blocks
        .iter()
        .flat_map(|block| {
            block.quads.iter().map(|quad| {
                DetailRow::new(
                    format!("{} at {}", block.syntax, block.order),
                    quad.to_string(),
                )
            })
        })
        .take(MAX_PREVIEW_CLAIMS)
        .collect();
    Some(DetailSection::new(title, rows))
}

pub(super) fn note(text: impl Into<String>) -> SwatchView {
    Box::new(
        cambium::el::<_, SwatchState, ()>("div", text.into())
            .attr("style", "padding: 3px 12px; font-size: 12px;"),
    )
}

fn button(label: impl Into<String>, intent: Intent) -> SwatchView {
    keyed_button(label, None, intent)
}

pub(super) fn keyed_button(
    label: impl Into<String>,
    key: Option<String>,
    intent: Intent,
) -> SwatchView {
    let mut control = cambium::el::<_, SwatchState, ()>("button", label.into())
        .attr("type", "button")
        .attr("class", "shell-control")
        .attr("style", "margin: 2px 12px;");
    if let Some(key) = key {
        control = control.attr("data-key", key);
    }
    Box::new(cambium::on_click(
        control,
        move |state: &mut SwatchState, _: cambium::PointerClick| {
            state.pending.push(SwatchIntent::Validation(intent.clone()));
        },
    ))
}

fn schema_toggle(label: String, source: KeptSource) -> SwatchView {
    Box::new(cambium::on_click(
        cambium::el::<_, SwatchState, ()>("button", label)
            .attr("type", "button")
            .attr("class", "shell-control")
            .attr("style", "margin: 2px 12px;"),
        move |state: &mut SwatchState, _: cambium::PointerClick| {
            if let Some(selection) = &mut state.neighborhood {
                let selected = &mut selection.validation.schema_selected;
                if let Some(index) = selected.iter().position(|page| page == &source) {
                    selected.remove(index);
                } else {
                    selected.push(source.clone());
                }
            }
        },
    ))
}

fn schema_picker(open: bool) -> SwatchView {
    Box::new(cambium::on_click(
        cambium::el::<_, SwatchState, ()>(
            "button",
            if open {
                "Hide schema sources"
            } else {
                "Select schema sources…"
            },
        )
        .attr("type", "button")
        .attr("class", "shell-control")
        .attr("style", "margin: 2px 12px;"),
        move |state: &mut SwatchState, _: cambium::PointerClick| {
            if let Some(selection) = &mut state.neighborhood {
                selection.validation.show_schema_choices = !open;
            }
        },
    ))
}

pub(super) fn controls(state: &State) -> Vec<SwatchView> {
    let mut rows = state.data.controls();
    if state.data.is_open() || (!state.has_claims && state.kept.is_none()) {
        return rows;
    }
    let displayed = state
        .result
        .as_ref()
        .and_then(|result| result.as_ref().ok());
    let diagnostics = displayed.map_or(&state.diagnostics, |report| &report.diagnostics);
    rows.push(note("Structured data"));
    rows.extend(diagnostics.iter().cloned().map(note));
    let Some(source) = &state.kept else {
        rows.push(note("Keep this source to validate its claims."));
        if let Some(target) = &state.keep {
            rows.push(button(
                "Keep current page as a source",
                Intent::Keep(target.clone()),
            ));
        }
        if !matches!(state.capture_status.as_str(), "Ready" | "Saved") {
            rows.push(note(state.capture_status.clone()));
        }
        if let Some(claims) = &state.claims {
            rows.push(Box::new(cambium::detail_panel(std::slice::from_ref(
                claims,
            ))));
        }
        return rows;
    };
    rows.extend(super::signature::controls(&state.signature, source));
    if state.pending.is_some() {
        rows.push(note("Validating kept source…"));
    } else if displayed.is_none_or(|report| report.historical.is_none()) {
        rows.push(button(
            "Validate with shapes…",
            Intent::Validate(source.clone()),
        ));
        rows.push(button(
            "Validate with ShEx and a shape map…",
            Intent::ValidateShEx(source.clone()),
        ));
        rows.push(button(
            "Validate with shape pack…",
            if state.schema_selected.is_empty() {
                Intent::ValidateWithPack(source.clone())
            } else {
                Intent::ValidateWithSchema(source.clone(), state.schema_selected.clone(), false)
            },
        ));
        rows.push(schema_picker(state.show_schema_choices));
        if state.show_schema_choices {
            rows.push(button(
                "Validate with shape pack and RDF files…",
                Intent::ValidateWithSchema(source.clone(), state.schema_selected.clone(), true),
            ));
            for (schema, url) in &state.schema_options {
                let selected = state.schema_selected.contains(schema);
                let capture: String = schema.capture_hash.chars().take(8).collect();
                rows.push(schema_toggle(
                    format!(
                        "{} as schema · {url} · {capture}",
                        if selected { "Remove" } else { "Use" }
                    ),
                    schema.clone(),
                ));
            }
        }
        rows.push(button(
            "Open saved validation for this capture",
            Intent::Reopen(source.clone()),
        ));
    }
    match &state.result {
        Some(Err(error)) => rows.push(note(error.clone())),
        Some(Ok(report)) => {
            rows.push(note(format!(
                "Source journal cursor {} · {}",
                report.projection.revision().cursor.0,
                if report.historical.is_some() {
                    "Historical, read-only"
                } else {
                    "Live"
                },
            )));
            if let Some(execution) = &report.execution {
                let state_name = if report.save_error.is_some() {
                    "Unsaved"
                } else {
                    "Saved report"
                };
                rows.push(note(format!("{state_name} · {}", execution.clock)));
                if let Some(checked) = execution.checked {
                    rows.push(note(format!(
                        "ShEx · Node and shape pairs checked: {checked}"
                    )));
                } else {
                    use mere_shacl::Recursion::{Greatest, Least};
                    let (mode, other, next) = if execution.greatest {
                        ("greatest", "least", Least)
                    } else {
                        ("least", "greatest", Greatest)
                    };
                    rows.push(note(format!("SHACL · {mode} fixed point")));
                    if report.historical.is_none()
                        && state.pending.is_none()
                        && report.save_error.is_none()
                    {
                        rows.push(button(
                            format!("Recheck with the {other} fixed point"),
                            Intent::ChangeRecursion(source.clone(), next),
                        ));
                    }
                }
                rows.push(note(format!(
                    "Engine: {} · Run {}",
                    execution.engine_label(),
                    &execution.id.to_string()[..8]
                )));
            } else {
                rows.push(note("Saved inputs only"));
            }
            if let Some(error) = &report.save_error {
                rows.push(note(format!("Report not saved: {error}")));
                if state.pending.is_none()
                    && let Some(retry) = &report.retry
                {
                    rows.push(button(
                        "Retry saving this report",
                        Intent::Retry(source.clone(), retry.clone()),
                    ));
                }
            } else if state.pending.is_none() {
                rows.push(button(
                    "Recheck these inputs",
                    Intent::Recheck(source.clone(), report.entry),
                ));
            }
            if report.historical.is_some() {
                rows.push(button(
                    "Return to live validation",
                    Intent::FollowLive(source.clone()),
                ));
            }
            for revision in &report.revisions {
                if report.entry != revision.id {
                    rows.push(button(
                        revision_label(revision, &report.revisions),
                        Intent::SelectRevision(source.clone(), revision.id),
                    ));
                }
            }
            if let Some(pack) = &report.pack_label {
                rows.push(note(pack.clone()));
            }
            if report.execution.is_some() && report.conforms {
                rows.push(note("The kept source conforms."));
            }
            for entry in &report.findings {
                if !entry.fields.is_empty() {
                    let section = DetailSection::new("Original finding", entry.fields.clone());
                    rows.push(Box::new(cambium::detail_panel(&[section])));
                }
                for (index, proof) in entry.proofs.iter().enumerate() {
                    let mut detail = vec![
                        DetailRow::new("Conclusion", proof.inferred.clone()),
                        DetailRow::new("Rule", proof.method.clone()),
                    ];
                    detail.extend(
                        proof
                            .premises
                            .iter()
                            .map(|p| DetailRow::new("Premise", p.clone())),
                    );
                    let section =
                        DetailSection::new(format!("Supporting inference {}", index + 1), detail);
                    rows.push(Box::new(cambium::detail_panel(&[section])));
                }
                let source = source.clone();
                let report_id = report.id;
                rows.push(Box::new(cambium::validation_finding_panel(
                    &entry.finding,
                    &entry.evidence,
                    state.selected.as_ref(),
                    move |state: &mut SwatchState, order| {
                        state
                            .pending
                            .push(SwatchIntent::Validation(Intent::OpenEvidence(
                                EvidenceTarget {
                                    source: source.clone(),
                                    report: report_id,
                                    order,
                                },
                            )));
                    },
                )));
            }
        },
        None => {},
    }
    if let Some(error) = &state.open_error {
        rows.push(note(error.clone()));
    }
    let claims = displayed.map_or(state.claims.as_ref(), |report| report.claims.as_ref());
    if let Some(claims) = claims {
        rows.push(Box::new(cambium::detail_panel(std::slice::from_ref(
            claims,
        ))));
    }
    rows
}

#[cfg(test)]
pub(crate) mod tests;
