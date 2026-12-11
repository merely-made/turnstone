// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Browser capture's graph, disclosed as a host dataset.
//!
//! [`crate::capture`] lands captured visits as page nodes carrying the
//! [`BROWSER_HISTORY_FACET`]. This reads those nodes and the document relations
//! the facet holds back out of a [`MereHost`] and discloses them as a
//! `scenomise.host-dataset/v1` envelope, the input the read-only Graphshell
//! viewer mounts. Pages become occurrences; each directed pair of pages a
//! relation kind joins becomes one relationship, with its encounter count in
//! the explanation. Nodes without the facet are not browsing and are left out.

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

/// The adapter named by each page occurrence's source reference.
pub const PAGE_ADAPTER: &str = "turnstone.browser-page/v1";
/// The adapter named by each relationship's evidence.
pub const RELATION_ADAPTER: &str = "turnstone.browser-relation/v1";
/// The method each relationship's provenance records.
pub const RELATION_METHOD: &str = "turnstone.browser-capture";

/// What the disclosure is called and where it says it came from.
#[derive(Clone, Debug)]
pub struct CaptureDisclosure {
    /// The source binding's resource, such as a named trail.
    pub resource: String,
    /// Who ran the capture, as provenance records it.
    pub provider: String,
}

/// The occurrence id a captured page discloses: its address without the
/// scheme, so ids stay readable and distinct pages stay distinct.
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
        BrowserRelationKind::BrowserReferrer => "Referred",
        BrowserRelationKind::FollowedLink => "Followed a link to",
        BrowserRelationKind::Redirect => "Redirected to",
        BrowserRelationKind::Reload => "Reloaded",
    }
}

fn text(value: impl Into<String>) -> ProjectionValue {
    ProjectionValue::Text(value.into())
}

/// Disclose every captured page on `host` and the relations between them.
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

    // One relationship per (from, to, kind), counting its encounters. Both
    // ends must be disclosed pages; a relation to a forgotten page is dropped.
    let mut pairs: BTreeMap<(String, String, &'static str), (BrowserRelationKind, u64, u64)> =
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
                .or_insert((relation.kind, 0, relation.at_ms));
            entry.1 += 1;
            entry.2 = entry.2.min(relation.at_ms);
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
            // The address stays in `page_url`; prose next to it would run
            // its punctuation into the link a reader or scanner extracts.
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
    let label = |url: &str| {
        pages[url]
            .latest_title
            .clone()
            .unwrap_or_else(|| url.to_owned())
    };
    let relationships = pairs
        .into_iter()
        .map(|((from, to, _), (kind, count, first_ms))| {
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
                    "Turnstone's browser capture recorded {count} encounter{} from {} to {}, first at {first_ms} ms.",
                    if count == 1 { "" } else { "s" },
                    label(&from),
                    label(&to),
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
            // The fixture host's own nodes carry no capture facet.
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

            // It round-trips through the viewer's own reader and graph view.
            let json = serde_json::to_string(&envelope).unwrap();
            let parsed = scenomise::host_dataset::parse_host_dataset(&json).unwrap();
            let view = crate::host_dataset_view::host_dataset_view(&parsed).unwrap();
            assert_eq!(view.graph.node_count(), 2);
        });
    }
}
