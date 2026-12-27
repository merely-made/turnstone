use cambium::button_with;

use super::{AuthoringRequest, AuthoringState, AuthoringView, button, el};
use crate::knot_saved_citations::Inventory;
use crate::saved_sources::{Key, Target};

pub(crate) struct CitationSelection {
    revision: blake3::Hash,
    expanded: Option<bool>,
    source: Option<Key>,
    wire: Option<String>,
    reverse: Option<Target>,
    exact: Option<usize>,
    pending: Option<usize>,
    detail: Option<String>,
}

fn selection_for(
    state: &mut AuthoringState,
    revision: blake3::Hash,
) -> Option<&mut CitationSelection> {
    if !state.with_citation_inventory(|current, _| revision == current) {
        return None;
    }
    if state.citations.as_ref().map(|state| state.revision) != Some(revision) {
        state.citations = Some(CitationSelection {
            revision,
            expanded: None,
            source: None,
            wire: None,
            reverse: None,
            exact: None,
            pending: None,
            detail: None,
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

fn jump(state: &mut AuthoringState, id: &str, revision: blake3::Hash) {
    if let Some(selection) = selection_for(state, revision) {
        selection.wire = Some(id.to_owned());
        state.requests.push(AuthoringRequest::JumpToCitation {
            id: id.to_owned(),
            expected_source: revision,
        });
    }
}

pub(super) fn view(state: &AuthoringState) -> Option<AuthoringView> {
    state.with_citation_inventory::<Option<AuthoringView>>(|revision, parsed| match parsed {
        Ok(inventory) if inventory.occurrences.is_empty() && inventory.exact.is_empty() => None,
        Ok(inventory) => {
            let selection = state
                .citations
                .as_ref()
                .filter(|selection| selection.revision == revision);
            let expanded = selection
                .and_then(|selection| selection.expanded)
                .unwrap_or(
                    state.width >= 420 && state.height >= 360 && inventory.occurrences.len() + inventory.exact.len() <= 6,
                );
            let toggle = button("Saved citations", move |state: &mut AuthoringState, _| {
                if let Some(selection) = selection_for(state, revision) {
                    selection.expanded = Some(!expanded);
                }
            })
            .attr("class", "knot-citation-toggle")
            .attr("aria-expanded", word(expanded))
            .attr("data-key", "quote-panel-toggle");
            let unlocated = expanded && inventory.occurrences.iter().any(|occurrence| occurrence.note_range.is_none());
            Some(Box::new(
                el(
                    "section",
                    (
                        toggle,
                        unlocated.then(|| el("div", "Some saved citations no longer have a unique passage in this revision.")),
                        (expanded && !inventory.exact.is_empty()).then(|| exact_passages(inventory, selection, revision)),
                        (expanded && !inventory.occurrences.is_empty()).then(|| render(inventory, selection, revision)),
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
    })
}

fn exact_passages(
    inventory: &Inventory,
    selection: Option<&CitationSelection>,
    revision: blake3::Hash,
) -> AuthoringView {
    let selected = selection.and_then(|s| s.exact);
    let controls: Vec<_> = inventory
        .exact
        .iter()
        .enumerate()
        .map(|(index, citation)| {
            let expanded = selected == Some(index);
            let title = format!("Citation {} · {}", index + 1, citation.target.part);
            let toggle = button(title, move |state: &mut AuthoringState, _| {
                if let Some(selection) = selection_for(state, revision) {
                    selection.exact = (!expanded).then_some(index);
                    selection.detail = None;
                    selection.pending = None;
                }
            })
            .attr("class", "knot-quote-wire")
            .attr("aria-expanded", word(expanded))
            .attr("data-key", format!("exact-quote-{}", index + 1));
            let opened = expanded.then(|| {
                let reveal = button("Reveal in Map", move |state: &mut AuthoringState, _| {
                    if let Some(selection) = selection_for(state, revision)
                        && selection.exact == Some(index)
                    {
                        selection.pending = Some(index);
                        selection.detail = None;
                    }
                })
                .attr("class", "knot-quote-reverse")
                .attr("data-key", "exact-quote-source");
                let notice = selection
                    .and_then(|s| s.detail.as_ref())
                    .map(|s| el("div", s.clone()).attr("aria-live", "polite"));
                el(
                    "div",
                    (
                        reveal,
                        notice,
                        el("div", citation.review())
                            .attr("style", "white-space: pre-wrap; overflow-wrap: anywhere;")
                            .attr("class", "knot-citation-range"),
                    ),
                )
            });
            el("div", (toggle, opened))
        })
        .collect();
    Box::new(el("div", controls).attr("aria-label", "Fixed parts from Map"))
}

impl crate::knot_authoring::KnotDocumentSession {
    pub(crate) fn take_part_citation(
        &mut self,
    ) -> Option<crate::document_parts::citation::Citation> {
        let selection = self.runner.state().citations.as_ref()?;
        let index = selection.pending?;
        let revision = selection.revision;
        let citation = self
            .runner
            .state()
            .with_citation_inventory(|current, parsed| {
                if current != revision || selection.exact != Some(index) {
                    return None;
                }
                parsed.ok()?.exact.get(index).cloned()
            });
        let current = self.check_part_source(&self.address).is_ok();
        self.runner.update(|state| {
            if let Some(selection) = state.citations.as_mut() {
                selection.pending = None;
                if !current || citation.is_none() {
                    selection.detail = Some("Use the saved note's current citation".into());
                }
            }
        });
        if current { citation } else { None }
    }

    pub(crate) fn citation_notice(&mut self, text: String) {
        self.runner.update(|state| {
            if let Some(selection) = state.citations.as_mut() {
                selection.detail = Some(text);
            }
        });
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

    let total: usize = inventory
        .groups
        .iter()
        .map(|group| group.passages.len())
        .sum();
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
                        selection.reverse = None;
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
        .filter(|group| selected_source == Some(&group.key))
        .flat_map(|group| &group.passages)
        .map(|passage| {
            let n = passage.occurrence_indexes[0] + 1;
            let address = passage.address.clone();
            let target = passage.target.clone();
            let range = range_label(&passage.target);
            let label = passage.excerpt.as_ref().map_or_else(
                || format!("Read saved passage from {}", passage.title),
                |text| format!("“{text}”"),
            );
            let count = passage.occurrence_indexes.len();
            let selected = reverse == Some(&passage.target);
            let expanded = count > 1 && selected;
            let sole = (count == 1).then(|| {
                let occurrence = &inventory.occurrences[passage.occurrence_indexes[0]];
                (occurrence.id.clone(), occurrence.note_range.is_some())
            });
            let unavailable = sole.as_ref().is_some_and(|(_, available)| !available);
            let uses = if count == 1 {
                "1 use".into()
            } else {
                format!("{count} uses")
            };
            let jumps = expanded.then(|| {
                let controls: Vec<_> = passage
                    .occurrence_indexes
                    .iter()
                    .map(|&index| {
                        let occurrence = &inventory.occurrences[index];
                        let id = occurrence.id.clone();
                        let ordinal = occurrence.ordinal;
                        let can_jump = occurrence.note_range.is_some();
                        button(
                            format!("Quote {ordinal}"),
                            move |state: &mut AuthoringState, _| {
                                if can_jump {
                                    jump(state, &id, revision);
                                }
                            },
                        )
                        .attr("class", "knot-quote-backlink")
                        .attr("aria-label", format!("Quote {ordinal} in this note"))
                        .attr(
                            "aria-pressed",
                            word(selected_wire == Some(occurrence.id.as_str())),
                        )
                        .attr("aria-disabled", word(!can_jump))
                        .attr("data-key", format!("quote-backlink-{ordinal}"))
                        .attr("data-citation-occurrence", occurrence.id.clone())
                    })
                    .collect();
                el("div", controls)
                    .attr("class", "knot-quote-backlinks")
                    .attr("aria-label", "Quotes of this passage")
                    .attr("data-key", "quote-reverse-results")
            });
            el(
                "div",
                (
                    el(
                        "div",
                        (
                            button(label, move |state: &mut AuthoringState, _| {
                                open(state, &address, revision);
                            })
                            .attr("class", "knot-saved-citation")
                            .attr("role", "link")
                            .attr("data-key", format!("quote-passage-{n}")),
                            el("span", range)
                                .attr("class", "knot-citation-range knot-passage-range"),
                            button(uses, move |state: &mut AuthoringState, _| {
                                if unavailable {
                                    return;
                                }
                                if let Some(selection) = selection_for(state, revision) {
                                    selection.reverse = if count > 1
                                        && selection.reverse.as_ref() == Some(&target)
                                    {
                                        None
                                    } else {
                                        Some(target.clone())
                                    };
                                }
                                if let Some((id, true)) = &sole {
                                    jump(state, id, revision);
                                }
                            })
                            .attr("class", "knot-quote-reverse")
                            .attr(
                                "aria-label",
                                format!(
                                    "{count} quote {} in this note",
                                    if count == 1 { "use" } else { "uses" }
                                ),
                            )
                            .attr(
                                if count == 1 {
                                    "aria-pressed"
                                } else {
                                    "aria-expanded"
                                },
                                word(selected),
                            )
                            .attr("aria-disabled", word(unavailable))
                            .attr("data-key", format!("quote-reverse-{n}")),
                        ),
                    )
                    .attr("class", "knot-quote-passage-row"),
                    jumps,
                ),
            )
        })
        .collect();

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
        ),
    ))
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
