use std::collections::{BTreeSet, HashMap};

use eidetic::{CaptureContent, Hash, ResourceCaptureStore};
use genet_static_dom::StaticDocument;
use graphshell_host::link_inspection::{
    LinkObservation, LinkTarget, ObservationLocator, ObservationSource, OccurrenceText,
    inspect_link, linked_accesses,
};
use graphshell_host::mere_host::MereHost;
use kernel::graph::RelationClaim;
use kernel::graph::apply::{GraphDelta, apply_graph_delta};
use mere::profile::core::ids as core_ids;
use muniment::Backend;
use periplus::FacetId;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use crate::capture::{
    CaptureBackend, CaptureBatch, CaptureError, HistoryCapturePolicy, canonical_url,
};
use crate::product::ProductHost;

const SCHEMA: &str = "graphshell.page-links/v1";
const RECORD_PREFIX: &str = "graphshell/page-links/v1/";
const CREATION_STAMP: &str = "visit.history";
pub const PAGE_LINKS_FACET: &str = "graphshell.page-links/v1";
pub const MAX_HTML_BYTES: usize = 1_200_000;
pub const MAX_OCCURRENCES: usize = 4096;
const MAX_DEPTH: usize = 400;
const MAX_TEXT_CHARS: usize = 1000;
const HARD_TARGETS: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLinkLimits {
    pub targets: usize,
}

impl Default for PageLinkLimits {
    fn default() -> Self {
        Self { targets: 64 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PageCoverage {
    pub truncated: bool,
    pub frames: u32,
    pub shadow_roots: u32,
    pub closed_components: u32,
    pub hidden: u32,
    pub fields: u32,
    pub withheld_links: u32,
    pub other_links: u32,
    pub data_blocks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObservedPage {
    pub url: String,
    pub base: String,
    pub title: String,
    pub html: String,
    pub coverage: PageCoverage,
    pub private: bool,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptContext {
    pub start: u64,
    pub end: u64,
    pub prefix: String,
    pub exact: String,
    pub suffix: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptOccurrence {
    pub order: usize,
    pub href: String,
    pub rel: Option<String>,
    pub text: String,
    pub target: Option<String>,
    pub address: Option<String>,
    pub context: Option<KeptContext>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptPageLinks {
    pub schema: String,
    pub url: String,
    pub base: String,
    pub title: String,
    pub captured_at_ms: u64,
    pub capture: String,
    pub coverage: PageCoverage,
    pub html: String,
    pub occurrences: Vec<KeptOccurrence>,
    pub total_occurrences: usize,
    pub shown: Vec<String>,
    pub total_targets: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageLinkSummary {
    pub kept: usize,
    pub unchanged: usize,
    pub refused: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct CreatedByCapture {
    page: String,
}

fn record_key(address: &str) -> String {
    format!("{RECORD_PREFIX}{}", Hash::of(address.as_bytes()).to_hex())
}

fn store_error(error: impl std::fmt::Display) -> CaptureError {
    CaptureError::Store(error.to_string())
}

fn asserter(persona: &str) -> String {
    format!("{persona}/page-links")
}

fn clipped(text: &str) -> String {
    match text.char_indices().nth(MAX_TEXT_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

fn too_deep(document: &StaticDocument) -> bool {
    let mut pending = vec![(document.document_node(), 0)];
    while let Some((id, depth)) = pending.pop() {
        if depth > MAX_DEPTH {
            return true;
        }
        pending.extend(
            document
                .node(id)
                .children()
                .iter()
                .map(|child| (*child, depth + 1)),
        );
    }
    false
}

fn without_fragment(url: &Url) -> Url {
    let mut bare = url.clone();
    bare.set_fragment(None);
    bare
}

pub fn extract(
    page: &ObservedPage,
    policy: &HistoryCapturePolicy,
    limits: PageLinkLimits,
) -> Option<KeptPageLinks> {
    if page.private || page.html.trim().is_empty() || page.html.len() > MAX_HTML_BYTES {
        return None;
    }
    let url = canonical_url(&page.url, policy).ok()?;
    let own = without_fragment(&Url::parse(&page.url).ok()?);
    let base = Url::parse(&page.base).ok()?;
    let document = StaticDocument::parse(&page.html);
    if too_deep(&document) {
        return None;
    }
    let found = gather::extract_link_occurrences(&document);
    let total_occurrences = found.len();
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::new();
    let mut occurrences = Vec::new();
    for occurrence in found.into_iter().take(MAX_OCCURRENCES) {
        let target = base
            .join(&occurrence.link.href)
            .ok()
            .filter(|target| matches!(target.scheme(), "http" | "https"));
        let address = target
            .as_ref()
            .filter(|target| without_fragment(target) != own)
            .and_then(|target| canonical_url(target.as_str(), policy).ok())
            .filter(|address| *address != url);
        if let Some(address) = &address
            && seen.insert(address.clone())
        {
            ordered.push(address.clone());
        }
        occurrences.push(KeptOccurrence {
            order: occurrence.document_order,
            href: occurrence.link.href,
            rel: occurrence.link.rel,
            text: clipped(&occurrence.link.text),
            target: target.map(String::from),
            address,
            context: occurrence.anchor.map(|anchor| KeptContext {
                start: anchor.position.start,
                end: anchor.position.end,
                prefix: anchor.quote.prefix,
                exact: clipped(&anchor.quote.exact),
                suffix: anchor.quote.suffix,
            }),
        });
    }
    let total_targets = ordered.len();
    ordered.truncate(limits.targets.min(HARD_TARGETS));
    Some(KeptPageLinks {
        schema: SCHEMA.into(),
        url,
        base: page.base.clone(),
        title: page.title.trim().to_owned(),
        captured_at_ms: page.at_ms,
        capture: Hash::of(page.html.as_bytes()).to_hex(),
        coverage: page.coverage.clone(),
        html: page.html.clone(),
        occurrences,
        total_occurrences,
        shown: ordered,
        total_targets,
    })
}

fn decode(bytes: &[u8]) -> Result<KeptPageLinks, CaptureError> {
    let record: KeptPageLinks = serde_json::from_slice(bytes)
        .map_err(|error| CaptureError::InvalidFacet(error.to_string()))?;
    if record.schema != SCHEMA || Hash::of(record.html.as_bytes()).to_hex() != record.capture {
        return Err(CaptureError::InvalidFacet(
            "the kept page does not match its record".into(),
        ));
    }
    Ok(record)
}

pub async fn load<B: Backend>(
    store: &B,
    address: &str,
) -> Result<Option<KeptPageLinks>, CaptureError> {
    store
        .get(&record_key(address))
        .await
        .map_err(store_error)?
        .map(|bytes| decode(&bytes))
        .transpose()
        .map(|record| record.filter(|record| record.url == address))
}

pub async fn keep_pages<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    policy: &HistoryCapturePolicy,
    pages: Vec<ObservedPage>,
    limits: PageLinkLimits,
    persona: &str,
    saved_at_secs: u64,
) -> Result<PageLinkSummary, CaptureError> {
    let mut summary = PageLinkSummary::default();
    for page in pages {
        let Some(record) = extract(&page, policy, limits) else {
            summary.refused += 1;
            continue;
        };
        let key = record_key(&record.url);
        let held = store.get(&key).await.map_err(store_error)?;
        let unchanged = held
            .as_deref()
            .and_then(|bytes| decode(bytes).ok())
            .is_some_and(|earlier| earlier.capture == record.capture && earlier.base == record.base);
        let (candidate, ()) = host.edit_candidate(|host| {
            host.through("browser.page-links".into(), |host| {
                project(host, &record, &asserter(persona))
            })
        })?;
        let batch = CaptureBatch::new(store);
        let ledger = ResourceCaptureStore::new(&batch);
        ledger
            .forget(&record.url, CaptureContent::ObservedDocument)
            .await
            .map_err(store_error)?;
        ledger
            .record(
                &record.url,
                Hash::of(record.html.as_bytes()),
                CaptureContent::ObservedDocument,
                record.captured_at_ms,
            )
            .await
            .map_err(store_error)?;
        let bytes = serde_json::to_vec(&record).map_err(store_error)?;
        batch.put(&key, &bytes).await.map_err(store_error)?;
        host.commit_candidate(candidate, saved_at_secs, batch.into_extra((key, held)))
            .await?;
        if unchanged {
            summary.unchanged += 1;
        } else {
            summary.kept += 1;
        }
    }
    Ok(summary)
}

fn observed_node<B: Backend>(
    host: &mut MereHost<B>,
    address: &str,
    title: &str,
    page: &str,
) -> Result<Uuid, CaptureError> {
    let created = host.graph().get_node_by_url(address).is_none();
    let id = host.create_address(address, title)?;
    if created {
        let key = host
            .graph()
            .get_node_key_by_id(id)
            .ok_or_else(|| CaptureError::InvalidFacet("created node is missing".into()))?;
        host.set_facet(
            key,
            PAGE_LINKS_FACET,
            serde_json::json!(CreatedByCapture { page: page.into() }),
        )?;
    }
    Ok(id)
}

fn own_statements<B: Backend>(
    host: &MereHost<B>,
    page: Uuid,
    asserter: &str,
) -> Result<HashMap<Uuid, Vec<String>>, CaptureError> {
    let mut held: HashMap<Uuid, Vec<String>> = HashMap::new();
    for neighbor in linked_accesses(host.graph(), page).map_err(CaptureError::InvalidFacet)? {
        let link = inspect_link(host.graph(), LinkTarget::new(page, neighbor.member))
            .map_err(CaptureError::InvalidFacet)?;
        let statements = link
            .records
            .into_iter()
            .filter(|record| record.displayed_from == page)
            .flat_map(|record| record.statements)
            .filter(|statement| statement.provenance_iri.as_deref() == Some(asserter))
            .map(|statement| statement.statement_id);
        held.entry(neighbor.member).or_default().extend(statements);
    }
    held.retain(|_, statements| !statements.is_empty());
    Ok(held)
}

fn withdraw<B: Backend>(
    host: &mut MereHost<B>,
    statements: impl IntoIterator<Item = String>,
    at_ms: u64,
    asserter: &str,
) -> Result<(), CaptureError> {
    for statement in statements {
        host.mutate_product_graph(|graph| {
            graph.withdraw_semantic_assertion(&statement, Some(at_ms), Some(asserter.to_owned()))
        })?;
    }
    Ok(())
}

fn project<B: Backend>(
    host: &mut MereHost<B>,
    record: &KeptPageLinks,
    asserter: &str,
) -> Result<(), CaptureError> {
    let page = observed_node(host, &record.url, &record.title, &record.url)?;
    let mut earlier = own_statements(host, page, asserter)?;
    for address in &record.shown {
        let target = observed_node(host, address, "", &record.url)?;
        if earlier.remove(&target).is_some() || target == page {
            continue;
        }
        let graph = host.graph();
        let (Some(from), Some(to)) = (
            graph.get_node_key_by_id(page),
            graph.get_node_key_by_id(target),
        ) else {
            return Err(CaptureError::InvalidFacet("linked node is missing".into()));
        };
        host.mutate_product_graph(|graph| {
            apply_graph_delta(
                graph,
                GraphDelta::AssertRelation {
                    from,
                    to,
                    relation: RelationClaim::of(core_ids::REL_HYPERLINK),
                    asserter_iri: asserter.to_owned(),
                },
            );
        })?;
    }
    withdraw(
        host,
        earlier.into_values().flatten(),
        record.captured_at_ms,
        asserter,
    )
}

pub async fn forget_page<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    policy: &HistoryCapturePolicy,
    address: &str,
    remove_objects: bool,
    persona: &str,
    saved_at_secs: u64,
) -> Result<bool, CaptureError> {
    let mut policy = policy.clone();
    policy.excluded_origins.clear();
    let address = canonical_url(address, &policy).map_err(CaptureError::RejectedAddress)?;
    let key = record_key(&address);
    let Some(held) = store.get(&key).await.map_err(store_error)? else {
        return Ok(false);
    };
    let targets = decode(&held).map(|record| record.shown).unwrap_or_default();
    let by = asserter(persona);
    let (candidate, ()) = host.edit_candidate(|host| {
        host.through("browser.page-links".into(), |host| {
            if let Some(page) = host.graph().get_node_by_url(&address).map(|(_, node)| node.id) {
                let statements = own_statements(host, page, &by)?;
                withdraw(
                    host,
                    statements.into_values().flatten(),
                    saved_at_secs.saturating_mul(1000),
                    &by,
                )?;
            }
            if remove_objects {
                for created in targets.iter().chain([&address]) {
                    remove_untouched(host, created, &address)?;
                }
            }
            Ok::<_, CaptureError>(())
        })
    })?;
    let batch = CaptureBatch::new(store);
    ResourceCaptureStore::new(&batch)
        .forget(&address, CaptureContent::ObservedDocument)
        .await
        .map_err(store_error)?;
    batch.delete(&key).await.map_err(store_error)?;
    host.commit_candidate(candidate, saved_at_secs, batch.into_extra((key, Some(held))))
        .await?;
    Ok(true)
}

fn remove_untouched<B: Backend>(
    host: &mut MereHost<B>,
    address: &str,
    page: &str,
) -> Result<(), CaptureError> {
    let Some((key, id)) = host
        .graph()
        .get_node_by_url(address)
        .map(|(key, node)| (key, node.id))
    else {
        return Ok(());
    };
    let created = host
        .graph()
        .facets()
        .get(&id, &FacetId::new(PAGE_LINKS_FACET))
        .and_then(|value| serde_json::from_value::<CreatedByCapture>(value.clone()).ok())
        .is_some_and(|created| created.page == page);
    let linked = linked_accesses(host.graph(), id).map_err(CaptureError::InvalidFacet)?;
    let added = host.graph().facets().facets_of(&id).is_some_and(|facets| {
        facets
            .iter()
            .any(|(facet, _)| ![PAGE_LINKS_FACET, CREATION_STAMP].contains(&facet.as_str()))
    });
    if created && linked.is_empty() && !added {
        host.mutate_product_graph(|graph| {
            apply_graph_delta(graph, GraphDelta::RemoveNode { key });
        })?;
    }
    Ok(())
}

impl KeptPageLinks {
    pub fn to_address<'a>(
        &'a self,
        address: &'a str,
    ) -> impl Iterator<Item = &'a KeptOccurrence> + 'a {
        self.occurrences
            .iter()
            .filter(move |occurrence| occurrence.address.as_deref() == Some(address))
    }

    pub fn observation(&self, occurrence: &KeptOccurrence) -> LinkObservation {
        LinkObservation {
            from: self.url.clone(),
            to: occurrence
                .target
                .clone()
                .unwrap_or_else(|| occurrence.href.clone()),
            predicate: "Links to".into(),
            source: self.url.clone(),
            capture: self.capture.clone(),
            acquisition: ObservationSource::ObservedDocument,
            locator: ObservationLocator::Hyperlink {
                order: occurrence.order,
                href: occurrence.href.clone(),
                rel: occurrence.rel.clone(),
                text: occurrence.text.clone(),
                anchor: occurrence.context.as_ref().map(|context| OccurrenceText {
                    start: context.start,
                    end: context.end,
                    prefix: context.prefix.clone(),
                    exact: context.exact.clone(),
                    suffix: context.suffix.clone(),
                }),
            },
        }
    }

    pub fn limits(&self) -> Vec<String> {
        let coverage = &self.coverage;
        let mut limits = Vec::new();
        if coverage.truncated {
            limits.push("The page was larger than the limit, so its end is missing.".to_owned());
        }
        if self.total_targets > self.shown.len() {
            limits.push(format!(
                "{} of {} linked addresses are on the canvas; every link is listed here.",
                self.shown.len(),
                self.total_targets
            ));
        }
        if self.total_occurrences > self.occurrences.len() {
            limits.push(format!(
                "{} of {} links were kept.",
                self.occurrences.len(),
                self.total_occurrences
            ));
        }
        for (count, one, many) in [
            (coverage.frames, "frame was not read", "frames were not read"),
            (
                coverage.shadow_roots,
                "component's inner content was not read",
                "components' inner content was not read",
            ),
            (
                coverage.closed_components,
                "component may hold content that cannot be read",
                "components may hold content that cannot be read",
            ),
            (coverage.hidden, "hidden part was left out", "hidden parts were left out"),
            (coverage.fields, "form field was left out", "form fields were left out"),
            (
                coverage.withheld_links,
                "link was withheld by your privacy settings or because it held a sign-in",
                "links were withheld by your privacy settings or because they held a sign-in",
            ),
            (coverage.other_links, "link is not a web address", "links are not web addresses"),
            (
                coverage.data_blocks,
                "embedded data block was kept but not interpreted",
                "embedded data blocks were kept but not interpreted",
            ),
        ] {
            if count > 0 {
                limits.push(format!("{count} {}.", if count == 1 { one } else { many }));
            }
        }
        limits
    }
}

#[cfg(test)]
mod tests;
