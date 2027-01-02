//! A completed check and the addresses of its immutable inputs and results.
use super::facts::{Facts, Row};
use super::pages::{Page, Parts, Reader};
use super::*;
use crate::saved_sources::KeptSource;
use crate::swatch_pane::validation::SchemaBlock;
use mere::acquire::page_claims::KeptPageClaims;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) type Pin = pandect::PinnedView<kernel::graph::Graph>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Proof {
    pub(crate) inferred: String,
    pub(crate) method: String,
    pub(crate) premises: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Execution {
    pub(crate) id: Uuid,
    pub(crate) engine: String,
    pub(crate) clock: String,
    settings: Settings,
    pub(crate) checked: Option<usize>,
    pub(crate) greatest: bool,
    pub(crate) rules: Option<String>,
}

impl Execution {
    pub(crate) fn engine_label(&self) -> String {
        let revision = |name: &str| {
            self.engine
                .split_whitespace()
                .find_map(|s| s.strip_prefix(name))
                .filter(|v| *v != "local")
                .map(|v| v.chars().take(9).collect::<String>())
        };
        let local = revision("sources:").or_else(|| revision("resolution:"));
        let Some(mere) = revision("mere:") else {
            return local.map_or_else(|| self.engine.clone(), |key| format!("Local build {key}"));
        };
        let lang = if self.checked.is_some() {
            "shex_validation:"
        } else {
            "shacl:"
        };
        let rudof = revision(lang)
            .or_else(|| revision("shacl:"))
            .unwrap_or_else(|| "local".to_owned());
        let ox = revision("spareval:").unwrap_or_else(|| "local".to_owned());
        format!("Mere {mere} · Rudof {rudof} · Oxigraph {ox}")
    }

    pub(super) fn capture(
        run: &mere_shacl::ValidationRun,
        projection: &Projection,
        settings: Settings,
    ) -> Self {
        let (checked, greatest, rules) = match projection {
            Projection::Shacl(v) => (
                None,
                v.report().recursion == mere_shacl::Recursion::Greatest,
                v.inference().map(|(_, key)| key.rule_digest.to_hex()),
            ),
            Projection::ShEx { report, .. } => (Some(report.checked), false, None),
            Projection::Saved { .. } => unreachable!("the validator must run first"),
        };
        Self {
            id: Uuid::new_v4(),
            engine: env!("VALIDATION_BUILD").to_string(),
            clock: run.now().to_string(),
            settings,
            checked,
            greatest,
            rules,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Index {
    pub execution: Execution,
    pub label: String,
    pub inputs: Page,
    summary: Page,
    findings: Vec<Page>,
    labels: Option<Page>,
}

impl Index {
    pub(super) fn pages(&self) -> impl Iterator<Item = &Page> {
        self.payloads().chain(&self.labels)
    }
    pub(super) fn payloads(&self) -> impl Iterator<Item = &Page> {
        [&self.inputs, &self.summary]
            .into_iter()
            .chain(&self.findings)
    }
}

#[derive(Serialize, Deserialize)]
struct Summary {
    revision: (Uuid, u64, String),
    capture: String,
    origin: String,
    pack: Option<String>,
    conforms: bool,
    total: usize,
    sources: Vec<String>,
    facts: String,
    blocks: Vec<Location>,
    schemas: Vec<(u64, String, String, Location)>,
    files: BTreeSet<u64>,
}

#[derive(Serialize, Deserialize)]
struct Location {
    order: u64,
    name: String,
    digest: [u8; 32],
}

impl Location {
    fn of(block: &SourceBlock) -> Self {
        let place = &block.place;
        let bytes = postcard::to_allocvec(&(&place.element_id, &place.text))
            .expect("strings are serializable");
        Self {
            order: place.order,
            name: block.name.clone(),
            digest: blake3::hash(&bytes).into(),
        }
    }
    fn resolve(
        self,
        places: &BTreeMap<u64, graphshell_host::page_markup::Place>,
    ) -> Option<SourceBlock> {
        let block = SourceBlock {
            name: self.name,
            place: places.get(&self.order)?.clone(),
        };
        (Self::of(&block).digest == self.digest).then_some(block)
    }
}

fn locate(
    dom: &StaticDocument,
    orders: BTreeSet<u64>,
) -> BTreeMap<u64, graphshell_host::page_markup::Place> {
    places(dom, &orders)
        .into_iter()
        .map(|place| (place.order, place))
        .collect()
}

struct Draft {
    entry: history::Entry,
    parts: Parts,
    source: KeptSource,
    generation: Uuid,
    epoch: Option<u64>,
    selected: Option<Uuid>,
    live: Option<Uuid>,
}

#[derive(Clone)]
pub struct Retry(Arc<Draft>);

impl PartialEq for Retry {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for Retry {}
impl std::fmt::Debug for Retry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Unsaved validation")
            .field(&self.0.entry.id)
            .finish()
    }
}

impl Retry {
    pub(super) fn capture(
        report: &mut Report,
        request: &ValidationRequest,
        shapes: &StoredShapes,
        schema: &[NamedNode],
        epoch: Option<u64>,
        live: Option<Uuid>,
        limits: &StorageLimits,
    ) -> Result<Self, String> {
        let revision = report.projection.revision();
        let kept = report.projection.kept();
        let sources: Vec<_> = std::iter::once(&kept.source)
            .chain(schema)
            .map(|s| s.as_str().to_string())
            .collect();
        let mut facts = Facts::from_pin(report.projection.pin(), &sources)?;
        let mut parts = Parts::default();
        let mut schemas = Vec::new();
        for (id, block) in &report.schema_blocks {
            let name = schema::source_iri(&block.source.key.annotation_manifest);
            schemas.push((
                *id,
                name.as_str().to_string(),
                block.origin.clone(),
                Location::of(&block.block),
            ));
        }
        let summary = Summary {
            revision: (
                revision.session.0,
                revision.cursor.0,
                revision.digest.clone(),
            ),
            capture: request.read.source.capture_hash.clone(),
            origin: report.origin.clone(),
            pack: report.pack_label.clone(),
            conforms: report.conforms,
            total: report.findings.len(),
            sources,
            facts: facts.digest(),
            blocks: report.blocks.iter().map(Location::of).collect(),
            schemas,
            files: report.schema_files.clone(),
        };
        let labels = facts.bind_shapes(&report.projection);
        let rows = report
            .findings
            .iter()
            .enumerate()
            .map(|(i, f)| Row::capture(&facts, &report.projection, i, f))
            .collect::<Vec<_>>();
        for (row, item) in rows.iter().zip(&mut report.findings) {
            item.fields = row.fields(&facts)?;
        }
        let original = Index {
            execution: report
                .execution
                .clone()
                .ok_or("Missing validation context.")?,
            label: shapes.label(),
            inputs: parts.add(&serde_json::to_vec(shapes).map_err(|e| e.to_string())?)?,
            summary: parts.add(&summary)?,
            findings: parts.pages(&rows, limits)?,
            labels: if labels.is_empty() {
                None
            } else {
                Some(parts.add(&labels)?)
            },
        };
        let entry = history::Entry {
            id: original.execution.id,
            session: revision.session.0,
            cursor: revision.cursor.0,
            digest: revision.digest.clone(),
            shapes: None,
            original: Some(original),
        };
        Ok(Self(Arc::new(Draft {
            entry,
            parts,
            source: request.read.source.clone(),
            generation: request.read.generation,
            epoch,
            selected: report.historical,
            live,
        })))
    }

    pub(super) fn entry(
        &self,
        request: &ValidationRequest,
        epoch: Option<u64>,
        history: &history::History,
    ) -> Result<&history::Entry, String> {
        if self.0.generation != request.read.generation
            || self.0.epoch != epoch
            || self.0.source != request.read.source
        {
            return Err("The unsaved result belongs to another source or profile opening.".into());
        }
        if history.live != self.0.live
            || history.selected != self.0.selected
            || history.entries.iter().any(|e| e.id == self.0.entry.id)
        {
            return Err("The validation selection has changed.".into());
        }
        Ok(&self.0.entry)
    }

    pub(super) async fn save<B: Backend>(
        &self,
        backend: &B,
        history: &mut history::History,
        limits: &StorageLimits,
    ) -> Result<(), String> {
        let draft = &*self.0;
        if history.selected != draft.selected {
            return Err("The validation selection has changed.".into());
        }
        if let Some(index) = &draft.entry.original {
            let read = &limits.operation_read;
            let mut input = read.max_input_bytes;
            let mut decoded = read.max_decode_bytes.min(read.max_alloc_bytes);
            for page in index.pages() {
                page.charge(limits, &mut input, &mut decoded)?;
            }
        }
        let old = history.clone();
        history.entries.push(draft.entry.clone());
        if draft.selected.is_some() {
            history.selected = Some(draft.entry.id);
        } else {
            history.live = Some(draft.entry.id);
            history.live_shapes = None;
        }
        let result = history.commit(backend, &draft.parts, limits).await;
        if result.is_err() {
            *history = old;
        }
        result
    }

    pub(super) async fn try_save<B: Backend>(
        &self,
        backend: &B,
        history: &mut history::History,
        limits: &StorageLimits,
        report: &mut Report,
    ) {
        if let Err(error) = self.save(backend, history, limits).await {
            report.retry = Some(self.clone());
            report.save_error = Some(error);
        } else {
            report.historical = history.selected;
            report.revisions = history.choices();
        }
    }

    pub(super) fn parts(&self) -> &Parts {
        &self.0.parts
    }
}

pub(super) struct Opening<'a> {
    pub id: Uuid,
    pub pin: Pin,
    pub kept: KeptPageClaims,
    pub origin: &'a str,
    pub capture: &'a str,
    pub page: &'a StaticDocument,
    pub context: &'a schema::ReadContext<'a>,
    pub historical: Option<Uuid>,
}

impl Opening<'_> {
    pub(super) async fn view<B: Backend>(
        self,
        reader: &mut Reader<'_, B>,
        entry: &history::Entry,
        history: &history::History,
    ) -> Result<Report, String> {
        let revision = self.pin.revision_identity();
        if !entry.matches(&revision) {
            return Err("Saved validation pin differs from the journal.".into());
        }
        let mut blocks = Vec::new();
        let mut schema_blocks = BTreeMap::new();
        let mut schema_files = BTreeSet::new();
        let mut findings = Vec::new();
        let mut pack_label = None;
        let mut conforms = false;
        let execution = if let Some(index) = &entry.original {
            let data: Summary = reader.get(&index.summary).await?;
            if index.execution.id != entry.id
                || data.revision != (entry.session, entry.cursor, entry.digest.clone())
                || data.capture != self.capture
                || data.origin != self.origin
                || data.sources.first().map(String::as_str) != Some(self.kept.source.as_str())
            {
                return Err(
                    "The saved report does not belong to this capture and revision.".into(),
                );
            }
            let mut facts = Facts::from_pin(&self.pin, &data.sources)?;
            if facts.digest() != data.facts {
                return Err("The original supporting facts are unavailable.".into());
            }
            if let Some(page) = &index.labels {
                facts.restore_labels(reader.get(page).await?)?;
            }
            let limits = &self
                .context
                .limits
                .as_ref()
                .map_err(Clone::clone)?
                .operation_read;
            if data.total as u64 > limits.max_visited_items {
                return Err("Validation finding visit limit reached.".into());
            }
            for page in &index.findings {
                let rows: Vec<Row> = reader.get(page).await?;
                if rows.len() > data.total.saturating_sub(findings.len()) {
                    return Err("Too many saved findings.".into());
                }
                for row in rows {
                    findings.push(row.expand(&facts)?);
                }
            }
            if findings.len() != data.total {
                return Err("An original finding is missing.".into());
            }
            let page = locate(self.page, data.blocks.iter().map(|b| b.order).collect());
            blocks = data
                .blocks
                .into_iter()
                .filter_map(|b| b.resolve(&page))
                .collect();
            if !data.schemas.is_empty() {
                let shapes = entry.inputs(reader).await?;
                let mut references = data.schemas;
                if let StoredShapes::Pack {
                    interpretation: Some(shapes::Interpretation::Rdfs { schema, .. }),
                    ..
                } = shapes
                {
                    for stored in &schema {
                        let schema::Stored::Kept { page } = stored else {
                            continue;
                        };
                        let name = schema::source_iri(&page.stored.annotation_manifest);
                        let read = KeptDocumentRead {
                            generation: self.context.generation,
                            source: page.source.clone(),
                            capture: page.capture.clone(),
                            stored: page.stored.clone(),
                            directory: self.context.directory.to_owned(),
                        };
                        let Ok((doc, _, _)) = read.read(
                            self.context.directory,
                            self.context.generation,
                            Some(self.context.custody),
                            self.context.store,
                            self.context.limits,
                        ) else {
                            continue;
                        };
                        let orders = references
                            .iter()
                            .filter(|(_, n, _, _)| n == name.as_str())
                            .map(|(_, _, _, loc)| loc.order)
                            .collect();
                        let places = locate(&StaticDocument::parse(&doc.body), orders);
                        let (own, others): (Vec<_>, _) = references
                            .into_iter()
                            .partition(|(_, n, _, _)| n == name.as_str());
                        references = others;
                        for (id, _, origin, loc) in own {
                            if doc.effective_url.as_deref() == Some(origin.as_str())
                                && let Some(block) = loc.resolve(&places)
                            {
                                schema_blocks.insert(
                                    id,
                                    SchemaBlock {
                                        source: page.source.clone(),
                                        origin,
                                        block,
                                    },
                                );
                            }
                        }
                    }
                }
            }
            schema_files = data.files;
            conforms = data.conforms;
            pack_label = data.pack;
            Some(index.execution.clone())
        } else {
            None
        };
        let claims = claim_preview(&self.kept.claims);
        let diagnostics = self
            .kept
            .claims
            .diagnostics
            .iter()
            .map(diagnostic)
            .collect();
        Ok(Report {
            id: self.id,
            origin: self.origin.to_owned(),
            blocks,
            conforms,
            execution,
            projection: Projection::Saved {
                pin: Box::new(self.pin),
                revision,
                kept: Box::new(self.kept),
            },
            historical: self.historical,
            revisions: history.choices(),
            pack_label,
            claims,
            diagnostics,
            findings,
            schema_blocks,
            schema_files,
            save_error: None,
            retry: None,
            entry: entry.id,
        })
    }
}
