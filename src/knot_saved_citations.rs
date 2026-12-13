// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The product's private-reader navigation over Knot-owned citation records.
//! No origin fetch, new evidence format, or alternate text resolver.
use chirograph::{KnotClipArtifactRoleV1, KnotClipSelectorV1};
use std::collections::HashMap;
use std::ops::Range;

use crate::saved_sources::{Key, Target, address, parse_address};

/// One citation block in the current Knot note revision. Repeated citations
/// have separate handles even when they open the same exact passage.
pub(crate) struct Occurrence {
    pub id: String,
    pub ordinal: usize,
    pub address: String,
    pub target: Target,
    pub title: String,
    /// Exact words recorded in the clip's text-quote selector.
    pub excerpt: Option<String>,
    /// Bytes of the matched clip paragraph in the current note revision.
    pub note_range: Option<Range<usize>>,
}

pub(crate) struct Passage {
    pub address: String,
    pub target: Target,
    pub title: String,
    pub excerpt: Option<String>,
    /// Zero-based indexes into the inventory's occurrences.
    pub occurrence_indexes: Vec<usize>,
}

pub(crate) struct SourceGroup {
    pub key: Key,
    pub passages: Vec<Passage>,
}

pub(crate) struct Inventory {
    pub occurrences: Vec<Occurrence>,
    pub groups: Vec<SourceGroup>,
}

#[cfg(test)]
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
#[cfg(test)]
pub(crate) fn inventory(source: &str) -> Result<Inventory, String> {
    inventory_at_revision(source, blake3::hash(source.as_bytes()))
}

/// `revision` is the digest of `source`, supplied by the caller's note cache.
pub(crate) fn inventory_at_revision(
    source: &str,
    revision: blake3::Hash,
) -> Result<Inventory, String> {
    inventory_with_context(source, revision, Vec::new())
}

pub(crate) fn inventory_with_context(
    source: &str,
    revision: blake3::Hash,
    context: Vec<knot::ResolvedClipCitation>,
) -> Result<Inventory, String> {
    let occurrences = saved_occurrences(source, revision, context)?;
    let mut groups: Vec<SourceGroup> = Vec::new();
    let mut group_indexes = HashMap::new();
    let mut passage_indexes = HashMap::new();
    for (occurrence_index, occurrence) in occurrences.iter().enumerate() {
        let key = &occurrence.target.key;
        let group_index = *group_indexes.entry(key).or_insert_with(|| {
            let index = groups.len();
            groups.push(SourceGroup {
                key: key.clone(),
                passages: Vec::new(),
            });
            index
        });
        let passages = &mut groups[group_index].passages;
        let passage_index = *passage_indexes
            .entry(&occurrence.target)
            .or_insert_with(|| {
                let index = passages.len();
                passages.push(Passage {
                    address: occurrence.address.clone(),
                    target: occurrence.target.clone(),
                    title: occurrence.title.clone(),
                    excerpt: None,
                    occurrence_indexes: Vec::new(),
                });
                index
            });
        passages[passage_index]
            .occurrence_indexes
            .push(occurrence_index);
    }
    for passage in groups.iter_mut().flat_map(|group| &mut group.passages) {
        let mut excerpts = passage
            .occurrence_indexes
            .iter()
            .filter_map(|&index| occurrences[index].excerpt.as_ref());
        if let Some(first) = excerpts.next()
            && excerpts.all(|other| other == first)
        {
            passage.excerpt = Some(first.clone());
        }
    }
    Ok(Inventory {
        occurrences,
        groups,
    })
}

fn saved_occurrences(
    source: &str,
    revision: blake3::Hash,
    context: Vec<knot::ResolvedClipCitation>,
) -> Result<Vec<Occurrence>, String> {
    let mut occurrences = Vec::new();
    let revision = revision.to_hex();
    let mut citations = Vec::new();
    for fence in citation_fences(source)? {
        let Some(citation) = knot::clip_citations(&source.as_bytes()[fence.clone()])?.pop() else {
            continue;
        };
        let body_start = (source[fence.end..].starts_with("\n\n")
            && (fence.start == 0 || source.as_bytes()[fence.start - 1] == b'\n'))
            .then_some(fence.end + 2);
        citations.push((citation, body_start));
    }
    citations.extend(
        context
            .into_iter()
            .map(|resolved| (resolved.citation, resolved.range.map(|range| range.start))),
    );
    for (index, (citation, body_start)) in citations.into_iter().enumerate() {
        let ordinal = index + 1;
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
        let quote = recorded_quote(&citation, range.end - range.start);
        let note_range = body_start.and_then(|start| {
            quote.and_then(|exact| authored_note_range(source, start, &citation, exact))
        });
        let excerpt = quote.map(str::to_owned);
        occurrences.push(Occurrence {
            id: format!("{revision}-{ordinal}"),
            ordinal,
            address: citation.source_url,
            target,
            title: citation.title.unwrap_or_else(|| "Saved source".into()),
            excerpt,
            note_range,
        });
    }
    Ok(occurrences)
}

const FENCE_OPEN: &str = "```knot.clip.provenance\n";
const FENCE_CLOSE: &str = "\n```";

/// Locate the envelope boundaries emitted by Knot. Its parser still owns
/// schema/version checks and typed receipt extraction for each envelope.
fn citation_fences(source: &str) -> Result<Vec<Range<usize>>, String> {
    let mut fences = Vec::new();
    let mut offset = 0;
    while let Some(start) = source[offset..].find(FENCE_OPEN) {
        let start = offset + start;
        let body = start + FENCE_OPEN.len();
        let end = source[body..]
            .find(FENCE_CLOSE)
            .ok_or("Clip provenance fence is not closed.")?;
        offset = body + end + FENCE_CLOSE.len();
        fences.push(start..offset);
    }
    Ok(fences)
}

fn recorded_quote(citation: &knot::KnotClipCitation, scalar_len: usize) -> Option<&str> {
    let mut quotes = citation
        .selectors
        .iter()
        .filter_map(|selector| match selector {
            KnotClipSelectorV1::TextQuote {
                artifact_role: KnotClipArtifactRoleV1::ObservedRepresentation,
                exact,
                ..
            } => Some(exact),
            _ => None,
        });
    let exact = quotes.next()?;
    (quotes.next().is_none() && !exact.trim().is_empty() && exact.chars().count() == scalar_len)
        .then_some(exact.as_str())
}

fn authored_note_range(
    source: &str,
    body_start: usize,
    citation: &knot::KnotClipCitation,
    exact: &str,
) -> Option<Range<usize>> {
    if body_start != 0 && source.as_bytes().get(body_start - 1) != Some(&b'\n') {
        return None;
    }
    let body = source.get(body_start..)?;
    let fragment = gather::clip::fragment_from_text(
        &citation.source_url,
        citation.title.clone(),
        exact,
        None,
        Vec::new(),
    );
    let mut document = inker::EngineDocument {
        address: fragment.source_url.clone(),
        title: None,
        content_type: "text/markdown".into(),
        lang: None,
        provenance: Default::default(),
        trust: inker::DocumentTrustState::Unknown,
        diagnostics: Vec::new(),
        navigation: Default::default(),
        blocks: gather::clip::fragment_blocks(&fragment),
    };
    let paragraph = document.blocks.pop()?;
    let heading = document.to_markdown();
    document.blocks = vec![paragraph];
    let rendered = document.to_markdown();
    let rendered = rendered.trim_end();
    let suffix = body.strip_prefix(&heading)?.strip_prefix(rendered)?;
    if !suffix.is_empty() && suffix != "\n" && !suffix.starts_with("\n\n") {
        return None;
    }
    let start = body_start + heading.len();
    Some(start..start + rendered.len())
}

#[cfg(test)]
#[path = "knot_saved_citations_tests.rs"]
pub(crate) mod tests;
