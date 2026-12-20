use std::collections::BTreeMap;

use graphshell_host::mere_host::MereHost;
use muniment::Backend;
use sceno::SourceRef;
use scenograph::SourceBinding;
use scenomise::host_dataset::{HOST_DATASET_SCHEMA_V1, HostDatasetRevision, HostDatasetV1};
use scenomise::projection::{
    DisclosedRelationship, ProjectionDataset, ProjectionFieldType, ProjectionOccurrence,
    ProjectionValue, RelationshipProvenance,
};

use crate::capture::{
    BROWSER_HISTORY_FACET, BrowserHistoryFacetV1, BrowserRelationKind, CaptureError,
};

pub const PAGE_ADAPTER: &str = "turnstone.browser-page/v1";
pub const RELATION_ADAPTER: &str = "turnstone.browser-relation/v1";
pub const RELATION_METHOD: &str = "turnstone.browser-capture";

#[derive(Clone, Debug)]
pub struct CaptureDisclosure {
    pub resource: String,
    pub provider: String,
}

pub fn occurrence_id(url: &str) -> String {
    url.split_once("://")
        .map_or(url, |(_, rest)| rest)
        .trim_end_matches('/')
        .to_owned()
}

fn kind_slug(kind: BrowserRelationKind) -> &'static str {
    match kind {
        BrowserRelationKind::BrowserReferrer => "browser_referrer",
        BrowserRelationKind::FollowedLink => "followed_link",
        BrowserRelationKind::Redirect => "redirect",
        BrowserRelationKind::Reload => "reload",
    }
}

fn kind_label(kind: BrowserRelationKind) -> &'static str {
    match kind {
        BrowserRelationKind::BrowserReferrer => "Referrer",
        BrowserRelationKind::FollowedLink => "Followed link",
        BrowserRelationKind::Redirect => "Redirect",
        BrowserRelationKind::Reload => "Reload",
    }
}

fn text(value: impl Into<String>) -> ProjectionValue {
    ProjectionValue::Text(value.into())
}

pub fn capture_host_dataset<B: Backend>(
    host: &MereHost<B>,
    disclosure: &CaptureDisclosure,
) -> Result<HostDatasetV1, CaptureError> {
    let mut pages = BTreeMap::new();
    for (_, node) in host.graph().nodes() {
        let url = node.url();
        let Some(value) = host.facet_value(url, BROWSER_HISTORY_FACET) else {
            continue;
        };
        let facet: BrowserHistoryFacetV1 = serde_json::from_value(value.clone())
            .map_err(|error| CaptureError::InvalidFacet(error.to_string()))?;
        pages.insert(url.to_owned(), facet);
    }

    let mut pairs: BTreeMap<(String, String, &'static str), (BrowserRelationKind, u64)> =
        BTreeMap::new();
    for facet in pages.values() {
        for relation in &facet.relations {
            if relation.from_url == relation.to_url
                || !pages.contains_key(&relation.from_url)
                || !pages.contains_key(&relation.to_url)
            {
                continue;
            }
            let entry = pairs
                .entry((
                    relation.from_url.clone(),
                    relation.to_url.clone(),
                    kind_slug(relation.kind),
                ))
                .or_insert((relation.kind, 0));
            entry.1 += 1;
        }
    }

    let last_seen = pages
        .values()
        .map(|facet| facet.last_seen_ms)
        .max()
        .unwrap_or(0);
    let revision = format!(
        "turnstone-capture:{}-pages:{}-relationships:{last_seen}",
        pages.len(),
        pairs.len()
    );
    let source = SourceBinding {
        authority: "turnstone".into(),
        domain: "browser-history".into(),
        resource: disclosure.resource.clone(),
    };
    let fields = BTreeMap::from([
        ("occurrence_id".into(), ProjectionFieldType::Text),
        ("label".into(), ProjectionFieldType::Text),
        ("summary".into(), ProjectionFieldType::Text),
        ("page_url".into(), ProjectionFieldType::Text),
        ("visits".into(), ProjectionFieldType::Number),
        ("first_seen_ms".into(), ProjectionFieldType::Number),
    ]);
    let occurrences = pages
        .iter()
        .map(|(url, facet)| {
            let id = occurrence_id(url);
            let title = facet
                .latest_title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| url.clone());
            let summary = format!(
                "Visited {} time{} in this capture.",
                facet.visit_count,
                if facet.visit_count == 1 { "" } else { "s" }
            );
            ProjectionOccurrence::new(
                id.clone(),
                SourceRef::new(PAGE_ADAPTER, url),
                BTreeMap::from([
                    ("occurrence_id".into(), text(id)),
                    ("label".into(), text(title)),
                    ("summary".into(), text(summary)),
                    ("page_url".into(), text(url.clone())),
                    (
                        "visits".into(),
                        ProjectionValue::Number(facet.visit_count as f64),
                    ),
                    (
                        "first_seen_ms".into(),
                        ProjectionValue::Number(facet.first_seen_ms as f64),
                    ),
                ]),
            )
        })
        .collect();
    let relationships = pairs
        .into_iter()
        .map(|((from, to, _), (kind, count))| {
            let id = format!(
                "{}:{}:{}",
                kind_slug(kind),
                occurrence_id(&from),
                occurrence_id(&to)
            );
            DisclosedRelationship {
                id: id.clone(),
                from_occurrence: occurrence_id(&from),
                to_occurrence: occurrence_id(&to),
                kind: kind_slug(kind).into(),
                label: kind_label(kind).into(),
                explanation: format!(
                    "Turnstone's browser capture recorded {count} encounter{}.",
                    if count == 1 { "" } else { "s" },
                ),
                provenance: RelationshipProvenance {
                    source: source.clone(),
                    source_revision: revision.clone().into(),
                    method: RELATION_METHOD.into(),
                    method_version: 1,
                    provider: disclosure.provider.clone(),
                    evidence: vec![SourceRef::new(RELATION_ADAPTER, &id)],
                },
            }
        })
        .collect();
    Ok(HostDatasetV1 {
        schema: HOST_DATASET_SCHEMA_V1.into(),
        dataset: ProjectionDataset {
            source,
            revision: revision.clone().into(),
            fields,
            occurrences,
        },
        relationships,
        revisions: vec![HostDatasetRevision {
            sequence: 1,
            revision: revision.into(),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{BrowserHistoryCapture, BrowserVisit, HistoryCapturePolicy};
    use graphshell_host::mere_host::{FIXTURE_PERSONA_ADDRESS, SelectedPersonaRef};
    use muniment::MemoryBackend;
    use serde::Deserialize;

    #[test]
    fn the_extension_fixture_discloses_two_pages_and_their_link() {
        pollster::block_on(async {
            #[derive(Deserialize)]
            struct Delivery {
                policy: HistoryCapturePolicy,
                visits: Vec<BrowserVisit>,
            }
            let delivery: Delivery =
                serde_json::from_str(include_str!("../web/fixtures/browser-history-intake.json"))
                    .unwrap();
            let backend = MemoryBackend::new();
            let mut store = backend.clone();
            let mut host = MereHost::fixture(
                backend.clone(),
                SelectedPersonaRef {
                    persona: FIXTURE_PERSONA_ADDRESS.to_string(),
                    profile: "profile:graphshell-capture".to_string(),
                },
                graphshell_host::mere_host::fixture_handlers(),
            )
            .unwrap();
            let mut capture = BrowserHistoryCapture::load(&mut store, delivery.policy)
                .await
                .unwrap();
            capture
                .ingest_batch(
                    &mut host,
                    &mut store,
                    delivery.visits,
                    "personae://persona/capture",
                    "personae://device/browser",
                    1,
                )
                .await
                .unwrap();
            let envelope = capture_host_dataset(
                &host,
                &CaptureDisclosure {
                    resource: "fixture".into(),
                    provider: "test".into(),
                },
            )
            .unwrap();
            let ids: Vec<_> = envelope
                .dataset
                .occurrences
                .iter()
                .map(|row| row.occurrence_id.as_str())
                .collect();
            assert_eq!(ids, ["example.net/from", "example.net/to"]);
            assert_eq!(envelope.relationships.len(), 1);
            let relation = &envelope.relationships[0];
            assert_eq!(relation.from_occurrence, "example.net/from");
            assert_eq!(relation.to_occurrence, "example.net/to");
            assert_eq!(relation.kind, "followed_link");

            let json = serde_json::to_string(&envelope).unwrap();
            let parsed = scenomise::host_dataset::parse_host_dataset(&json).unwrap();
            let view = crate::host_dataset_view::host_dataset_view(&parsed).unwrap();
            assert_eq!(view.graph.node_count(), 2);
        });
    }
}
