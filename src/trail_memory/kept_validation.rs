// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use incipit_session::IncipitSessions;
use std::path::{Path, PathBuf};

use crate::MereSessions;
use cambium::{DetailRow, DetailSection, ValidationEvidence, ValidationFinding};
use graphshell_host::pinned_shacl::PinnedValidation;
use muniment::{Backend, DirectoryBackend, FjallStore};
use oxrdf::NamedNode;
use uuid::Uuid;

use super::kept_document_read::in_session_directory;
use super::{KeptDocumentRead, SourceCustody, SystemTime};
use crate::action::Update;
use crate::panes::PaneId;
use crate::research_storage::StorageLimits;
use crate::swatch_pane::validation::{FindingView, Reply, Report, Response, Shapes, claim_preview};

const SHAPES_KEY: &str = "validation-shapes.json";

mod evidence;
pub use evidence::EvidenceRequest;
mod history;
mod inference_evidence;
mod schema;
mod shapes;
use shapes::StoredShapes;

#[cfg(test)]
mod tests;

pub enum Command {
    Validate(ValidationRequest),
    OpenEvidence(EvidenceRequest),
}

impl Command {
    pub(super) fn run(
        self,
        directory: &Path,
        generation: Uuid,
        custody: Option<&SourceCustody>,
        store: Option<&FjallStore>,
        limits: &Result<StorageLimits, String>,
    ) -> Update {
        let reply = match self {
            Self::Validate(request) => {
                Reply::Report(request.run(directory, generation, custody, store, limits))
            },
            Self::OpenEvidence(request) => {
                Reply::Evidence(request.run(directory, generation, custody, limits))
            },
        };
        Update::KeptSourceValidated(Box::new(reply))
    }
}

pub struct ValidationRequest {
    pub request: Uuid,
    pub pane: PaneId,
    pub(crate) read: KeptDocumentRead,
    pub shapes: Shapes,
}

impl ValidationRequest {
    pub(super) fn run(
        self,
        directory: &Path,
        generation: Uuid,
        custody: Option<&SourceCustody>,
        store: Option<&FjallStore>,
        limits: &Result<StorageLimits, String>,
    ) -> Response {
        let result = self.run_scoped(directory, generation, custody, store, limits);
        Response {
            generation: self.read.generation,
            request: self.request,
            pane: self.pane,
            source: self.read.source,
            result,
        }
    }

    fn run_scoped(
        &self,
        directory: &Path,
        generation: Uuid,
        custody: Option<&SourceCustody>,
        store: Option<&FjallStore>,
        limits: &Result<StorageLimits, String>,
    ) -> Result<Report, String> {
        let (document, custody, epoch) = self
            .read
            .read(directory, generation, custody, store, limits)?;
        let journal_path = journal_path(directory, &self.read.stored.annotation_manifest);
        let result = pollster::block_on(validate_capture(
            self,
            document,
            &journal_path,
            custody,
            epoch,
            limits
                .as_ref()
                .map_err(Clone::clone)?
                .operation_read
                .max_value_bytes,
            &schema::ReadContext {
                directory,
                generation,
                custody,
                store,
                limits,
            },
        ));
        if !custody.remains_current(epoch) {
            return Err("Profile custody changed during validation.".into());
        }
        result
    }
}

fn journal_path(directory: &Path, manifest: &str) -> PathBuf {
    let manifest = eidetic::Hash::of(manifest.as_bytes()).to_hex();
    directory.join("structured-validation").join(manifest)
}

async fn validate_capture(
    request: &ValidationRequest,
    document: crate::content::FetchedDocument,
    journal_path: &Path,
    custody: &SourceCustody,
    epoch: Option<u64>,
    history_limit: usize,
    schema_read: &schema::ReadContext<'_>,
) -> Result<Report, String> {
    let origin = document
        .effective_url
        .as_deref()
        .ok_or("The kept source has no effective address.")?;
    let address = url::Url::parse(origin).map_err(|error| error.to_string())?;
    let dom = genet_static_dom::StaticDocument::parse(&document.body);
    let base = crate::swatch_pane::document_base(&dom, &address);
    let extracted = crate::swatch_pane::process_html_json_ld(
        &dom,
        &base,
        &crate::swatch_pane::JsonLdScriptSelection::All,
        crate::swatch_pane::JsonLdProcessingStrictness::PreserveDiagnostics,
    )
    .expect("all-script selection accepts an empty document");
    let blocks = extracted.blocks;
    let source = schema::source_iri(&request.read.stored.annotation_manifest);

    if matches!(
        request.shapes,
        Shapes::Reopen | Shapes::FollowLive | Shapes::SelectRevision(_)
    ) && !journal_path.is_dir()
    {
        return Err("This kept source has no saved validation.".into());
    }
    let disk = DirectoryBackend::open(journal_path).map_err(|error| error.to_string())?;
    let backend = sporran::WalletSealedBackend::with_sealer(disk, custody.sealer.clone());
    let mut history = history::History::load(&backend, history_limit).await?;
    let mut changed = false;
    if history.live_shapes.is_none()
        && let Some(bytes) = backend
            .get(SHAPES_KEY)
            .await
            .map_err(|error| error.to_string())?
    {
        history.live_shapes =
            Some(serde_json::from_slice(&bytes).map_err(|error| error.to_string())?);
        changed = true;
    }
    if history.selected.is_some() && request.shapes.changes_shapes() {
        return Err("Return to live validation before changing shapes.".into());
    }
    let selected = match &request.shapes {
        Shapes::SelectRevision(id) => Some(*id),
        Shapes::Reopen => history.selected,
        _ => None,
    };
    let (shapes, checked_shapes) = match &request.shapes {
        Shapes::File(path) => StoredShapes::read_turtle(path)?,
        Shapes::Pack(path) => StoredShapes::read_pack(path, Vec::new())?,
        Shapes::PackWithSchema { path, files, kept } => {
            let schema = kept
                .iter()
                .cloned()
                .map(|page| schema::Stored::Kept {
                    page: Box::new(page),
                })
                .map(Ok)
                .chain(files.iter().map(|path| schema::Stored::from_file(path)))
                .collect::<Result<_, _>>()?;
            StoredShapes::read_pack(path, schema)?
        },
        Shapes::SelectRevision(_) | Shapes::Reopen if selected.is_some() => {
            let shapes = history
                .entry(selected.expect("selected above"))?
                .shapes
                .clone();
            let checked = shapes.check()?;
            (shapes, checked)
        },
        Shapes::Reopen | Shapes::FollowLive => {
            let shapes = history
                .live_shapes
                .clone()
                .ok_or("This kept source has no saved validation.")?;
            let checked = shapes.check()?;
            (shapes, checked)
        },
        Shapes::Choose | Shapes::ChoosePack | Shapes::ChoosePackWithSchema { .. } => {
            return Err("Choose a shapes file first.".into());
        },
        Shapes::SelectRevision(_) => unreachable!("selection is present"),
    };
    let sessions = MereSessions::new(backend.clone());
    let author = mere::model::author::Author::engine("turnstone-structured-source", "1");
    let mut session = match sessions
        .latest_live()
        .await
        .map_err(|error| error.to_string())?
    {
        Some(manifest) => sessions
            .open(manifest.session_id)
            .await
            .map_err(|error| error.to_string())?,
        None if matches!(
            request.shapes,
            Shapes::Reopen | Shapes::FollowLive | Shapes::SelectRevision(_)
        ) =>
        {
            return Err("The saved validation journal is unavailable.".into());
        },
        None => sessions.begin(author.clone(), None),
    };
    if !custody.remains_current(epoch) {
        return Err("Profile custody changed before validation.".into());
    }
    let mut schemas = checked_shapes
        .schema
        .iter()
        .map(|schema| schema.check(schema_read))
        .collect::<Result<Vec<_>, _>>()?;
    let mut schema_names = std::collections::HashSet::from([&source]);
    if schemas
        .iter()
        .any(|entry| !schema_names.insert(&entry.name))
    {
        return Err("Choose distinct schema sources for this validation.".into());
    }
    if request.shapes.changes_shapes() {
        session
            .admit_page_claims(
                author.clone(),
                &source,
                &extracted.claims,
                SystemTime::now(),
            )
            .await
            .map_err(|error| error.to_string())?;
        for schema in &schemas {
            session
                .admit_page_claims(
                    author.clone(),
                    &schema.name,
                    &schema.claims,
                    SystemTime::now(),
                )
                .await
                .map_err(|error| error.to_string())?;
        }
    }
    let mut cursor = session.journal().live_cursor();
    if let Some(id) = selected {
        cursor.0 = history.entry(id)?.cursor;
    }
    let pin = session.pin(cursor).map_err(|error| error.to_string())?;
    if let Some(id) = selected
        && !history.entry(id)?.matches(&pin.revision_identity())
    {
        return Err("The saved validation revision no longer matches its journal.".into());
    }
    let schema_inputs: Vec<_> = schemas.iter().map(|schema| schema.name.clone()).collect();
    for schema in &mut schemas {
        if let schema::Evidence::Kept { claims, .. } = &mut schema.evidence {
            *claims = pin
                .kept_page_claims(&schema.name)
                .map_err(|error| error.to_string())?
                .ok_or("A saved schema graph is unavailable at this validation revision.")?;
        }
    }
    let schema_evidence: Vec<_> = schemas.into_iter().map(|schema| schema.evidence).collect();
    let projection = match &checked_shapes.rules {
        Some(rules) => PinnedValidation::validate_with_rules(
            pin,
            &source,
            &checked_shapes.graph,
            rules,
            &schema_inputs,
            &mere::rules::EvalOptions::default(),
        ),
        None => PinnedValidation::validate(pin, &source, &checked_shapes.graph),
    }
    .map_err(|error| format!("SHACL validation failed: {error}"))?;
    if !custody.remains_current(epoch) {
        return Err("Profile custody changed during validation.".into());
    }
    if request.shapes.changes_shapes() && history.live_shapes.as_ref() != Some(&shapes) {
        history.live_shapes = Some(shapes.clone());
        changed = true;
    }
    if selected.is_none()
        && !history
            .entries
            .iter()
            .any(|entry| entry.matches(projection.revision()) && entry.shapes == shapes)
    {
        let revision = projection.revision();
        history.entries.push(history::Entry {
            id: Uuid::new_v4(),
            session: revision.session.0,
            cursor: revision.cursor.0,
            digest: revision.digest.clone(),
            shapes: shapes.clone(),
        });
        changed = true;
    }
    if history.selected != selected {
        history.selected = selected;
        changed = true;
    }
    if changed {
        history.save(&backend, history_limit).await?;
    }
    if !custody.remains_current(epoch) {
        return Err("Profile custody changed while saving validation selection.".into());
    }
    let revisions = history
        .entries
        .iter()
        .map(|entry| crate::swatch_pane::validation::RevisionChoice {
            id: entry.id,
            cursor: entry.cursor,
            shapes: entry.shapes.label(),
        })
        .collect();
    Ok(report_view(ReportInput {
        id: request.request,
        projection,
        pack_label: checked_shapes.pack_label,
        origin,
        capture: &request.read.source.capture_hash,
        blocks,
        historical: selected,
        revisions,
        shapes: &checked_shapes.graph,
        schemas: &schema_evidence,
    }))
}

struct ReportInput<'a> {
    id: Uuid,
    projection: PinnedValidation,
    pack_label: Option<String>,
    origin: &'a str,
    capture: &'a str,
    blocks: Vec<fleece::EmbeddedJsonLdBlock>,
    historical: Option<Uuid>,
    revisions: Vec<crate::swatch_pane::validation::RevisionChoice>,
    shapes: &'a oxrdf::Graph,
    schemas: &'a [schema::Evidence],
}

fn report_view(input: ReportInput<'_>) -> Report {
    let ReportInput {
        id,
        projection,
        pack_label,
        origin,
        capture,
        blocks,
        historical,
        revisions,
        shapes,
        schemas,
    } = input;
    let report = projection.report();
    let kept = projection.kept();
    let sources = inference_evidence::Sources::new(&blocks, schemas);
    let findings = report
        .findings
        .iter()
        .map(|finding| {
            let path = finding.path.as_ref().and_then(|path| path.predicate());
            let mut evidence = kept
                .evidence_for(&finding.focus_node, path)
                .into_iter()
                .map(|block| {
                    let mut rows = vec![
                        DetailRow::new("Source", origin),
                        DetailRow::new("Capture", capture),
                    ];
                    rows.extend(
                        block
                            .quads
                            .iter()
                            .filter(|quad| {
                                quad.object == finding.focus_node
                                    || match (&quad.subject, &finding.focus_node) {
                                        (
                                            oxrdf::NamedOrBlankNode::NamedNode(subject),
                                            oxrdf::Term::NamedNode(node),
                                        ) => subject == node,
                                        (
                                            oxrdf::NamedOrBlankNode::BlankNode(subject),
                                            oxrdf::Term::BlankNode(node),
                                        ) => subject == node,
                                        _ => false,
                                    }
                            })
                            .take(8)
                            .map(|quad| DetailRow::new("Claim", quad.to_string())),
                    );
                    ValidationEvidence {
                        id: block.order,
                        detail: DetailSection::new(
                            format!("JSON-LD block {}", block.order.saturating_add(1)),
                            rows,
                        ),
                    }
                })
                .collect();
            inference_evidence::attach(
                &mut evidence,
                &projection,
                finding,
                shapes,
                schemas,
                &sources,
            );
            FindingView {
                finding: ValidationFinding {
                    focus_node: finding.focus_node.to_string(),
                    path: finding.path.as_ref().map(ToString::to_string),
                    severity: finding.severity.clone(),
                    message: finding.message.clone(),
                },
                evidence,
            }
        })
        .collect();
    let claims = claim_preview(&kept.claims);
    let diagnostics = kept
        .claims
        .diagnostics
        .iter()
        .map(|issue| {
            format!(
                "JSON-LD block {}: {}",
                issue.order.saturating_add(1),
                issue.message
            )
        })
        .collect();
    Report {
        id,
        origin: origin.into(),
        blocks,
        conforms: report.conforms,
        projection,
        historical,
        revisions,
        pack_label,
        claims,
        diagnostics,
        findings,
        schema_blocks: sources.blocks,
        schema_files: sources.files,
    }
}
