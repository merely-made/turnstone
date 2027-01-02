use incipit_session::IncipitSessions;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::MereSessions;
use cambium::{DetailRow, DetailSection, ValidationEvidence, ValidationFinding};
use genet_static_dom::StaticDocument;
use graphshell_host::page_markup::places;
use graphshell_host::pinned_shacl::PinnedValidation;
use mere::acquire::page_claims::PageClaims;
use muniment::{Backend, DirectoryBackend, FjallStore};
use oxrdf::NamedNode;
use uuid::Uuid;

use super::kept_document_read::in_session_directory;
use super::{KeptDocumentRead, SourceCustody, SystemTime};
use crate::action::Update;
use crate::panes::PaneId;
use crate::research_storage::StorageLimits;
use crate::swatch_pane::read_statements;
use crate::swatch_pane::validation::{
    FindingView, Projection, Reply, Report, Response, Shapes, SourceBlock, claim_preview,
    diagnostic, place_name,
};

const SHAPES_KEY: &str = "validation-shapes.json";

mod evidence;
pub use evidence::EvidenceRequest;
mod facts;
mod history;
pub(crate) mod original;
mod pages;
pub use original::Retry;
mod inference_evidence;
mod schema;
mod settings;
use settings::Settings;
mod shapes;
mod view;
use shapes::StoredShapes;
use view::report_view;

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
    let dom = StaticDocument::parse(&document.body);
    let source = schema::source_iri(&request.read.stored.annotation_manifest);
    let passive = matches!(
        request.shapes,
        Shapes::Reopen | Shapes::FollowLive | Shapes::SelectRevision(_) | Shapes::Retry(_)
    );
    let requires_journal =
        passive || matches!(request.shapes, Shapes::Recursion(_) | Shapes::Recheck(_));
    if requires_journal && !journal_path.is_dir() {
        return Err("This kept source has no saved validation.".into());
    }
    let disk = DirectoryBackend::open(journal_path).map_err(|e| e.to_string())?;
    let backend = sporran::WalletSealedBackend::with_sealer(disk, custody.sealer.clone());
    let limits = schema_read.limits.as_ref().map_err(Clone::clone)?;
    let mut history = history::History::load(&backend, history_limit).await?;
    if history.live.is_none()
        && history.live_shapes.is_none()
        && let Some(bytes) = backend.get(SHAPES_KEY).await.map_err(|e| e.to_string())?
    {
        if bytes.len() > history_limit {
            return Err("The legacy validation inputs exceed the value limit.".into());
        }
        history.live_shapes = Some(serde_json::from_slice(&bytes).map_err(|e| e.to_string())?);
    }
    if history.selected.is_some() && request.shapes.changes_shapes() {
        return Err("Return to live validation before changing shapes.".into());
    }
    let author = mere::model::author::Author::engine("turnstone-structured-source", "1");
    let sessions = MereSessions::new(backend.clone());
    let mut session = match sessions.latest_live().await.map_err(|e| e.to_string())? {
        Some(manifest) => sessions
            .open(manifest.session_id)
            .await
            .map_err(|e| e.to_string())?,
        None if requires_journal => {
            return Err("The saved validation journal is unavailable.".into());
        },
        None => sessions.begin(author.clone(), None),
    };
    let mut cursor = session.journal().live_cursor();
    let mut selected = match request.shapes {
        Shapes::SelectRevision(id) => Some(id),
        Shapes::FollowLive => None,
        _ => history.selected,
    };
    if passive {
        let retry = if let Shapes::Retry(ticket) = &request.shapes {
            Some(ticket)
        } else {
            None
        };
        let mut reader = pages::Reader::new(&backend, limits, retry.map(Retry::parts));
        let mut changed = history.selected != selected;
        let entry = if let Some(ticket) = retry {
            let entry = ticket.entry(request, epoch, &history)?;
            if selected.is_none()
                && !entry.matches(
                    &session
                        .pin(cursor)
                        .map_err(|e| e.to_string())?
                        .revision_identity(),
                )
            {
                return Err("The live journal changed before this result could be saved.".into());
            }
            entry.clone()
        } else if let Some(id) = selected {
            history.entry(id)?.clone()
        } else {
            let pin = session.pin(cursor).map_err(|e| e.to_string())?;
            let rev = pin.revision_identity();
            let previous = history
                .live
                .map(|id| history.entry(id))
                .transpose()?
                .or_else(|| {
                    history
                        .entries
                        .iter()
                        .rev()
                        .find(|e| e.matches(&rev) && e.shapes == history.live_shapes)
                })
                .cloned();
            if let Some(entry) = previous.as_ref().filter(|v| v.matches(&rev)) {
                if history.live.is_none() {
                    history.live = Some(entry.id);
                    history.live_shapes = None;
                    changed = true;
                }
                entry.clone()
            } else if let Some(entry) = previous
                .as_ref()
                .filter(|_| matches!(request.shapes, Shapes::Reopen))
            {
                selected = Some(entry.id);
                changed = true;
                entry.clone()
            } else {
                let shapes = history.live_inputs(&mut reader).await?;
                let entry = history::Entry {
                    id: Uuid::new_v4(),
                    session: rev.session.0,
                    cursor: rev.cursor.0,
                    digest: rev.digest,
                    shapes: Some(shapes),
                    original: None,
                };
                history.live = Some(entry.id);
                history.entries.push(entry.clone());
                changed = true;
                entry
            }
        };
        cursor.0 = entry.cursor;
        let pin = session.pin(cursor).map_err(|e| e.to_string())?;
        let kept = pin
            .kept_page_claims(&source)
            .map_err(|e| e.to_string())?
            .ok_or("The kept page is absent at this revision.")?;
        let mut report = original::Opening {
            id: request.request,
            pin,
            kept,
            origin,
            capture: &request.read.source.capture_hash,
            page: &dom,
            context: schema_read,
            historical: selected,
        }
        .view(&mut reader, &entry, &history)
        .await?;
        if !custody.remains_current(epoch) {
            return Err("Profile custody changed while reading validation.".into());
        }
        if let Some(ticket) = retry {
            ticket
                .try_save(&backend, &mut history, limits, &mut report)
                .await;
        } else if changed {
            history.selected = selected;
            history.save(&backend, history_limit).await?;
        }
        return Ok(report);
    }
    let mut reader = pages::Reader::new(&backend, limits, None);
    let (shapes, checked_shapes) = match &request.shapes {
        Shapes::Recheck(id) => {
            if selected.or(history.live) != Some(*id) {
                return Err("The selected validation has changed.".into());
            }
            let entry = history.entry(*id)?;
            cursor.0 = entry.cursor;
            let shapes = entry.inputs(&mut reader).await?;
            let checked = shapes.check()?;
            (shapes, checked)
        },
        Shapes::Recursion(mode) => {
            let mut shapes = history.live_inputs(&mut reader).await?;
            shapes.set_recursion(*mode)?;
            let checked = shapes.check()?;
            (shapes, checked)
        },
        Shapes::ShEx { schema, map } => StoredShapes::read_shex(schema, map)?,
        Shapes::File(path) => StoredShapes::read_turtle(path)?,
        Shapes::Pack(path) => StoredShapes::read_pack(path, Vec::new())?,
        Shapes::PackWithSchema { path, files, kept } => {
            let schema = kept
                .iter()
                .cloned()
                .map(|page| {
                    Ok(schema::Stored::Kept {
                        page: Box::new(page),
                    })
                })
                .chain(files.iter().map(|path| schema::Stored::from_file(path)))
                .collect::<Result<_, _>>()?;
            StoredShapes::read_pack(path, schema)?
        },
        _ => return Err("Choose a shapes file first.".into()),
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
    if request.shapes.changes_shapes() && !matches!(request.shapes, Shapes::Recursion(_)) {
        let claims = read_statements(&dom, &address, &Default::default());
        session
            .admit_page_claims(author.clone(), &source, &claims, SystemTime::now())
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
    if request.shapes.changes_shapes() {
        cursor = session.journal().live_cursor();
    }
    let pin = session.pin(cursor).map_err(|error| error.to_string())?;
    if let Shapes::Recheck(id) = request.shapes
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
    let run = mere_shacl::ValidationRun::default();
    let settings;
    let projection = if let Some((compiled, map)) = checked_shapes.shex {
        let revision = pin.revision_identity();
        let kept = pin
            .kept_page_claims(&source)
            .map_err(|e| e.to_string())?
            .ok_or("The kept page is absent at this revision.")?;
        let options = mere_shex::ValidationOptions::default();
        settings = Settings::ShEx {
            reasons: options.reasons,
            query: options.limits.into(),
        };
        let report = compiled
            .validate(
                mere::dataset::IndexedRead::asserted(kept.dataset(), mere::dataset::View::Live),
                mere_shex::GraphSelector::Named(source.clone().into()),
                &map,
                &options,
            )
            .map_err(|error| format!("ShEx validation failed: {error}"))?;
        if report.ended != mere::query::Ended::Complete {
            return Err(format!("ShEx validation incomplete: {:?}", report.ended));
        }
        Projection::ShEx {
            pin: Box::new(pin),
            revision,
            kept: Box::new(kept),
            report,
        }
    } else {
        let options = mere_shacl::ValidationOptions {
            recursion: shapes.recursion(),
            run: Some(run.clone()),
            ..Default::default()
        };
        let eval = mere::rules::EvalOptions::default();
        settings = Settings::shacl(&options, &run, checked_shapes.rules.as_ref().map(|_| &eval));
        let checked = match &checked_shapes.rules {
            Some(rules) => PinnedValidation::validate_with_rules_options(
                pin,
                &source,
                &checked_shapes.graph,
                rules,
                &schema_inputs,
                &eval,
                &options,
            ),
            None => PinnedValidation::validate_with_options(
                pin,
                &source,
                &checked_shapes.graph,
                &options,
            ),
        }
        .map_err(|error| format!("SHACL validation failed: {error}"))?;
        if checked.report().ended != mere::query::Ended::Complete {
            return Err(format!(
                "SHACL validation incomplete: {:?}",
                checked.report().ended
            ));
        }
        Projection::Shacl(Box::new(checked))
    };
    if !custody.remains_current(epoch) {
        return Err("Profile custody changed during validation.".into());
    }
    let execution = original::Execution::capture(&run, &projection, settings);
    let mut report = report_view(
        ReportInput {
            id: request.request,
            projection,
            pack_label: checked_shapes.pack_label,
            origin,
            capture: &request.read.source.capture_hash,
            page: &dom,
            historical: selected,
            revisions: history.choices(),
            shapes: &checked_shapes.graph,
            schemas: &schema_evidence,
        },
        execution,
    );
    match Retry::capture(
        &mut report,
        request,
        &shapes,
        &schema_inputs,
        epoch,
        history.live,
        limits,
    ) {
        Ok(ticket) => {
            if !custody.remains_current(epoch) {
                return Err("Profile custody changed while packing findings.".into());
            }
            ticket
                .try_save(&backend, &mut history, limits, &mut report)
                .await;
        },
        Err(e) => report.save_error = Some(e),
    }
    Ok(report)
}

struct ReportInput<'a> {
    id: Uuid,
    projection: Projection,
    pack_label: Option<String>,
    origin: &'a str,
    capture: &'a str,
    page: &'a StaticDocument,
    historical: Option<Uuid>,
    revisions: Vec<crate::swatch_pane::validation::RevisionChoice>,
    shapes: &'a oxrdf::Graph,
    schemas: &'a [schema::Evidence],
}

/// The parts of a page at these places.
fn source_blocks(
    page: &StaticDocument,
    claims: &PageClaims,
    orders: &BTreeSet<u64>,
) -> Vec<SourceBlock> {
    places(page, orders)
        .into_iter()
        .map(|place| SourceBlock {
            name: name_at(claims, place.order),
            place,
        })
        .collect()
}

fn name_at(claims: &PageClaims, order: u64) -> String {
    let blocks = claims.blocks.iter().filter(|block| block.order == order);
    place_name(blocks.map(|block| block.syntax), order)
}
