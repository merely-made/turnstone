// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The product's private-reader navigation over Knot-owned citation records.
//! No origin fetch, new evidence format, or alternate text resolver.
use chirograph::{KnotClipArtifactRoleV1, KnotClipSelectorV1};
use std::collections::{HashMap, HashSet};

use crate::saved_sources::{Key, Target, address, parse_address};

/// One citation block in the current Knot note revision. Repeated citations
/// have separate handles even when they open the same exact passage.
pub(crate) struct Occurrence {
    pub id: String,
    pub ordinal: usize,
    pub address: String,
    pub target: Target,
    pub title: String,
}

pub(crate) struct Passage {
    pub address: String,
    pub target: Target,
    pub title: String,
}

pub(crate) struct SourceGroup {
    pub key: Key,
    pub passages: Vec<Passage>,
}

pub(crate) struct Inventory {
    pub occurrences: Vec<Occurrence>,
    pub groups: Vec<SourceGroup>,
}

impl Inventory {
    pub fn occurrences_for<'a>(
        &'a self,
        target: &'a Target,
    ) -> impl Iterator<Item = &'a Occurrence> {
        self.occurrences
            .iter()
            .filter(move |occurrence| &occurrence.target == target)
    }
}

/// Read this note's exact saved passage citations. Grouping retains the first
/// appearance of each source and counts each full passage target once.
pub(crate) fn inventory(source: &str) -> Result<Inventory, String> {
    let occurrences = saved_occurrences(source)?;
    let mut groups: Vec<SourceGroup> = Vec::new();
    let mut group_indexes = HashMap::new();
    let mut seen_targets = HashSet::new();
    for occurrence in &occurrences {
        if !seen_targets.insert(&occurrence.target) {
            continue;
        }
        let key = &occurrence.target.key;
        let index = *group_indexes.entry(key).or_insert_with(|| {
            let index = groups.len();
            groups.push(SourceGroup {
                key: key.clone(),
                passages: Vec::new(),
            });
            index
        });
        groups[index].passages.push(Passage {
            address: occurrence.address.clone(),
            target: occurrence.target.clone(),
            title: occurrence.title.clone(),
        });
    }
    Ok(Inventory {
        occurrences,
        groups,
    })
}

pub(crate) fn controls(source: &str) -> Result<Vec<(String, String)>, String> {
    Ok(saved_occurrences(source)?
        .into_iter()
        .enumerate()
        .map(|(index, occurrence)| {
            (
                format!("Read saved passage {}: {}", index + 1, occurrence.title),
                occurrence.address,
            )
        })
        .collect())
}

fn saved_occurrences(source: &str) -> Result<Vec<Occurrence>, String> {
    let mut occurrences = Vec::new();
    let revision = eidetic::Hash::of(source.as_bytes()).to_hex();
    for (index, citation) in knot::clip_citations(source.as_bytes())?
        .into_iter()
        .enumerate()
    {
        if !citation.source_url.starts_with("mere://saved-source/") {
            continue;
        }
        let target = parse_address(&citation.source_url)?
            .ok_or("The saved citation has no private reader identity.")?;
        let range = target
            .selector
            .as_ref()
            .ok_or("The saved citation has no exact range.")?;
        let mut whole = target.clone();
        whole.selector = None;
        let canonical = address(&whole)?;
        let references: Vec<_> = citation
            .evidence
            .iter()
            .filter(|r| {
                r.role == KnotClipArtifactRoleV1::ObservedRepresentation
                    && r.canonical_uri == canonical
                    && format!("blake3:{}", r.digest) == target.text_hash
            })
            .collect();
        let [reference] = references.as_slice() else {
            return Err(
                "The saved citation's artifact identity differs from its reader target.".into(),
            );
        };
        reference.blob_hash()?;
        let positions: Vec<_> = citation
            .selectors
            .iter()
            .filter_map(|s| match s {
                KnotClipSelectorV1::TextPosition {
                    artifact_role: KnotClipArtifactRoleV1::ObservedRepresentation,
                    start,
                    end,
                } => Some((*start, *end)),
                _ => None,
            })
            .collect();
        if positions != vec![(range.start as u64, range.end as u64)] {
            return Err("The saved citation's scalar range differs from its reader target.".into());
        }
        let ordinal = index + 1;
        occurrences.push(Occurrence {
            id: format!("{revision}-{ordinal}"),
            ordinal,
            address: citation.source_url,
            target,
            title: citation.title.unwrap_or_else(|| "Saved source".into()),
        });
    }
    Ok(occurrences)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use knot::KnotClipEvidenceStore;

    pub(crate) fn fixture() -> (String, crate::saved_sources::Target) {
        let text = "café · 🐦 · café";
        let target = crate::saved_sources::Target {
            key: crate::saved_sources::Key {
                session: crate::panes::SessionId::new(),
                graph: crate::panes::GraphId::new(),
                node: uuid::Uuid::new_v4(),
                annotation_manifest: eidetic::Hash::of(b"A1").to_string(),
            },
            text_hash: eidetic::Hash::of(text.as_bytes()).to_string(),
            selector: Some(crate::saved_sources::Selector { start: 11, end: 15 }),
        };
        let content = crate::saved_sources::Content {
            edition: None,
            title: "A1".into(),
            origin: "https://gone.test/A".into(),
            captured_at_ms: 42,
            text: text.into(),
            text_hash: target.text_hash.clone(),
            raw_manifest: eidetic::Hash::of(b"raw").to_string(),
        };
        let clip = crate::saved_sources::clip(&content, &target).unwrap();
        assert_eq!(clip.text, "café");
        assert!(clip.links.is_empty());
        let temp = tempfile::tempdir().unwrap();
        let mut store = knot::FileClipEvidenceStore::new(temp.path(), 4096);
        let reference = store
            .retain(&chirograph::KnotClipArtifactV1 {
                role: KnotClipArtifactRoleV1::ObservedRepresentation,
                media_type: clip.artifacts[0].media_type.clone(),
                canonical_uri: clip.artifacts[0].canonical_uri.clone(),
                bytes: clip.artifacts[0].bytes.clone(),
            })
            .unwrap();
        let value = serde_json::json!({"schema":chirograph::KNOT_CLIP_INSERT_SCHEMA_V2,"source_url":clip.source_url,"title":clip.title,"selectors":[KnotClipSelectorV1::TextPosition {artifact_role:KnotClipArtifactRoleV1::ObservedRepresentation,start:11,end:15},KnotClipSelectorV1::TextQuote {artifact_role:KnotClipArtifactRoleV1::ObservedRepresentation,exact:"café".into(),prefix:None,suffix:None}],"evidence":[reference]});
        (
            format!("# My authored observation\n\n```knot.clip.provenance\n{value}\n```\n\ncafé\n"),
            target,
        )
    }

    #[test]
    fn saved_citation_control_binds_artifact_and_exact_range() {
        let (source, target) = fixture();
        let expected = crate::saved_sources::address(&target).unwrap();
        assert_eq!(
            controls(&source).unwrap(),
            vec![("Read saved passage 1: A1".into(), expected.clone())]
        );
        assert_eq!(
            knot::clip_citations(source.as_bytes()).unwrap()[0]
                .read_passage(0, "café · 🐦 · café".as_bytes())
                .unwrap(),
            "café"
        );
        for tampered in [
            source.replace("start=11", "start=10"),
            source.replace("\"start\":11", "\"start\":10"),
            source.replace(&expected, &expected.replace("start=11", "start=10")),
        ] {
            assert!(controls(&tampered).is_err());
        }
        assert!(
            controls(&source.replace("```knot.clip.provenance\n", "```knot.clip.provenance\n{"))
                .is_err()
        );
    }

    #[test]
    fn inventory_keeps_occurrences_and_counts_exact_passages_once() {
        let (source, target) = fixture();
        let address = crate::saved_sources::address(&target).unwrap();
        let external = source.replace(&address, "https://external.test/passage");
        let earlier = source
            .replace("start=11&end=15", "start=0&end=4")
            .replace("\"start\":11", "\"start\":0")
            .replace("\"end\":15", "\"end\":4");
        let other_capture = source.replace(
            &eidetic::Hash::of(b"A1").to_hex(),
            &eidetic::Hash::of(b"B1").to_hex(),
        );
        let note = format!("{source}\n{external}\n{source}\n{earlier}\n{other_capture}");
        let reading = inventory(&note).unwrap();
        let occurrences = reading.occurrences_for(&target).collect::<Vec<_>>();
        assert_eq!(occurrences.len(), 2);
        assert_eq!((occurrences[0].ordinal, occurrences[1].ordinal), (1, 3));
        assert_ne!(occurrences[0].id, occurrences[1].id);
        assert_eq!(reading.groups.len(), 2);
        assert_eq!(reading.groups[0].key, target.key);
        assert_eq!(reading.groups[0].passages.len(), 2);
        assert_eq!(reading.groups[0].passages[0].target, target);
        assert_eq!(reading.groups[0].passages[0].address, address);
        assert_eq!(reading.groups[0].passages[0].title, "A1");
        assert_ne!(reading.groups[1].key, target.key);
        assert_eq!(reading.groups[1].passages.len(), 1);
        assert_eq!(controls(&note).unwrap()[1].0, "Read saved passage 2: A1");

        let edited = inventory(&format!("{note}\nAn edit to the note.\n")).unwrap();
        assert_ne!(reading.occurrences[0].id, edited.occurrences[0].id);
    }
}
