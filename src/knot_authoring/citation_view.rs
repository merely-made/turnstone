// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::HashMap;

use cambium::button_with;

use super::{AuthoringRequest, AuthoringState, AuthoringView, button, el};
use crate::knot_saved_citations::{Inventory, Occurrence, inventory};
use crate::saved_sources::{Key, Target};

pub(crate) struct CitationSelection {
    revision: blake3::Hash,
    expanded: Option<bool>,
    source: Option<Key>,
    wire: Option<String>,
    reverse: Option<Target>,
}

fn selection_for(
    state: &mut AuthoringState,
    revision: blake3::Hash,
) -> Option<&mut CitationSelection> {
    if blake3::hash(state.editor.source().as_bytes()) != revision {
        return None;
    }
    if state.citations.as_ref().map(|state| state.revision) != Some(revision) {
        state.citations = Some(CitationSelection {
            revision,
            expanded: None,
            source: None,
            wire: None,
            reverse: None,
        });
    }
    state.citations.as_mut()
}

fn open(state: &mut AuthoringState, address: &str, expected_source: blake3::Hash) {
    state.requests.push(AuthoringRequest::OpenSavedCitation {
        address: address.to_owned(),
        expected_source,
    });
}

pub(super) fn view(state: &AuthoringState) -> Option<AuthoringView> {
    let source = state.editor.source();
    match inventory(source) {
        Ok(inventory) if inventory.occurrences.is_empty() => None,
        Ok(inventory) => {
            let revision = blake3::hash(source.as_bytes());
            let selection = state
                .citations
                .as_ref()
                .filter(|selection| selection.revision == revision);
            let expanded = selection
                .and_then(|selection| selection.expanded)
                .unwrap_or(
                    state.width >= 420 && state.height >= 360 && inventory.occurrences.len() <= 6,
                );
            let toggle = button("Saved citations", move |state: &mut AuthoringState, _| {
                if let Some(selection) = selection_for(state, revision) {
                    selection.expanded = Some(!expanded);
                }
            })
            .attr("class", "knot-citation-toggle")
            .attr("aria-expanded", word(expanded))
            .attr("data-key", "quote-panel-toggle");
            Some(Box::new(
                el(
                    "section",
                    (
                        toggle,
                        expanded.then(|| render(&inventory, selection, revision)),
                    ),
                )
                .attr(
                    "class",
                    if state.width < 420 {
                        "knot-citations compact"
                    } else {
                        "knot-citations"
                    },
                )
                .attr("aria-label", "Saved citations"),
            ))
        },
        Err(error) => Some(Box::new(
            el("div", format!("Saved citations unavailable: {error}"))
                .attr("class", "knot-citations"),
        )),
    }
}

fn render(
    inventory: &Inventory,
    selection: Option<&CitationSelection>,
    revision: blake3::Hash,
) -> AuthoringView {
    let selected_source = selection.and_then(|selection| selection.source.as_ref());
    let selected_wire = selection.and_then(|selection| selection.wire.as_deref());
    let reverse = selection.and_then(|selection| selection.reverse.as_ref());
    let mut first_occurrence = HashMap::new();
    for (index, occurrence) in inventory.occurrences.iter().enumerate() {
        first_occurrence
            .entry(&occurrence.target)
            .or_insert((index, occurrence));
    }

    let wires: Vec<_> = inventory
        .occurrences
        .iter()
        .map(|occurrence| {
            let id = occurrence.id.clone();
            let address = occurrence.address.clone();
            let range = range_label(&occurrence.target);
            button_with(
                (
                    el("span", ())
                        .attr("class", "knot-wire-track")
                        .attr("aria-hidden", "true"),
                    el("span", format!("quotes {}", occurrence.ordinal)),
                    el("span", ())
                        .attr("class", "knot-wire-track knot-wire-end")
                        .attr("aria-hidden", "true"),
                    el(
                        "span",
                        (
                            el("span", occurrence.title.clone()).attr("class", "knot-wire-title"),
                            el("span", range.clone()).attr("class", "knot-citation-range"),
                        ),
                    )
                    .attr("class", "knot-wire-destination"),
                ),
                move |state: &mut AuthoringState, _| {
                    if let Some(selection) = selection_for(state, revision) {
                        selection.wire = Some(id.clone());
                    }
                    open(state, &address, revision);
                },
            )
            .attr("class", "knot-quote-wire")
            .attr(
                "aria-label",
                format!(
                    "Quote {} in this note to {}, {range}",
                    occurrence.ordinal, occurrence.title
                ),
            )
            .attr(
                "aria-pressed",
                word(selected_wire == Some(occurrence.id.as_str())),
            )
            .attr("data-key", format!("quote-wire-{}", occurrence.ordinal))
            .attr("data-citation-occurrence", occurrence.id.clone())
            .attr(
                "data-reverse-match",
                word(reverse == Some(&occurrence.target)),
            )
        })
        .collect();

    let total = first_occurrence.len();
    let tiles: Vec<_> = inventory
        .groups
        .iter()
        .enumerate()
        .map(|(index, group)| {
            let key = group.key.clone();
            let title = group.passages[0].title.clone();
            let count = group.passages.len();
            let caption = format!("{count} of {total} passages");
            button_with(
                (
                    el("span", title.clone()).attr("class", "knot-quote-source-title"),
                    el("span", caption).attr("class", "knot-quote-share-count"),
                ),
                move |state: &mut AuthoringState, _| {
                    if let Some(selection) = selection_for(state, revision) {
                        selection.source = if selection.source.as_ref() == Some(&key) {
                            None
                        } else {
                            Some(key.clone())
                        };
                    }
                },
            )
            .attr("class", "knot-quote-share")
            .attr(
                "aria-label",
                format!("{title}, {count} of {total} saved passages"),
            )
            .attr("aria-pressed", word(selected_source == Some(&group.key)))
            .attr("data-key", format!("quote-share-{}", index + 1))
            .attr("data-passage-count", count.to_string())
            .attr("style", format!("flex-grow: {count};"))
        })
        .collect();

    let passages: Vec<_> = inventory
        .groups
        .iter()
        .filter(|group| selected_source.is_none_or(|key| key == &group.key))
        .flat_map(|group| &group.passages)
        .map(|passage| {
            let (index, occurrence) = first_occurrence[&passage.target];
            let n = index + 1;
            let address = passage.address.clone();
            let target = passage.target.clone();
            el(
                "div",
                (
                    button(
                        read_label(index, occurrence),
                        move |state: &mut AuthoringState, _| {
                            open(state, &address, revision);
                        },
                    )
                    .attr("class", "knot-saved-citation")
                    .attr("data-key", format!("quote-passage-{n}")),
                    el("span", range_label(&passage.target))
                        .attr("class", "knot-citation-range knot-passage-range"),
                    button(
                        "What quotes this passage?",
                        move |state: &mut AuthoringState, _| {
                            if let Some(selection) = selection_for(state, revision) {
                                selection.reverse = Some(target.clone());
                            }
                        },
                    )
                    .attr("class", "knot-quote-reverse")
                    .attr("aria-pressed", word(reverse == Some(&passage.target)))
                    .attr("data-key", format!("quote-reverse-{n}")),
                ),
            )
            .attr("class", "knot-quote-passage-row")
        })
        .collect();

    let backlinks = reverse.map(|target| {
        let matches: Vec<_> = inventory
            .occurrences_for(target)
            .map(|occurrence| {
                let id = occurrence.id.clone();
                button(
                    format!("Quote {} in this note", occurrence.ordinal),
                    move |state: &mut AuthoringState, _| {
                        if let Some(selection) = selection_for(state, revision) {
                            selection.wire = Some(id.clone());
                        }
                    },
                )
                .attr("class", "knot-quote-backlink")
                .attr(
                    "aria-pressed",
                    word(selected_wire == Some(occurrence.id.as_str())),
                )
                .attr("data-key", format!("quote-backlink-{}", occurrence.ordinal))
                .attr("data-citation-occurrence", occurrence.id.clone())
            })
            .collect();
        el(
            "div",
            (
                el("div", "Quotes of this passage").attr("class", "knot-quote-heading"),
                el("div", matches).attr("class", "knot-quote-backlinks"),
            ),
        )
        .attr("data-key", "quote-reverse-results")
    });

    Box::new(el(
        "div",
        (
            el(
                "div",
                (
                    el(
                        "section",
                        (
                            el("div", "Quotes from this note").attr("class", "knot-quote-heading"),
                            el("div", wires).attr("class", "knot-quote-wires"),
                        ),
                    )
                    .attr("class", "knot-quote-column"),
                    el(
                        "section",
                        (
                            el("div", "Passages by saved source")
                                .attr("class", "knot-quote-heading"),
                            el("div", tiles).attr("class", "knot-quote-tiles"),
                        ),
                    )
                    .attr("class", "knot-quote-column"),
                ),
            )
            .attr("class", "knot-quote-views"),
            el("div", passages)
                .attr("class", "knot-quote-passages")
                .attr("data-key", "quote-passages"),
            backlinks,
        ),
    ))
}

fn read_label(index: usize, occurrence: &Occurrence) -> String {
    format!("Read saved passage {}: {}", index + 1, occurrence.title)
}

fn range_label(target: &Target) -> String {
    let range = target
        .selector
        .as_ref()
        .expect("saved passage has an exact range");
    let start = range.start + 1;
    if start == range.end {
        format!("Character {start}")
    } else {
        format!("Characters {start}–{}", range.end)
    }
}

fn word(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}
