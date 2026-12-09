// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The chip on Cambium: one readable line, a badge, `Copy citation`, and the
//! `Evidence & Digests` disclosure. The host owns whether it is open.

use cambium::{
    AnyView, DisclosureState, GenetCtx, GenetElement, PointerClick, button, disclosure_with, el,
};

use super::{EVIDENCE_LABEL, ProvenanceChip};

pub(crate) type ChipView<State, Action> = Box<dyn AnyView<State, Action, GenetCtx, GenetElement>>;

/// Draw `chip`. `id` names this chip's disclosure within its pane. Evidence
/// rows are built only while open, so a closed chip puts no address, digest
/// or id in the tree a person or a screen reader meets.
pub(crate) fn chip_view<State, Action, Toggle, OnCopy>(
    chip: &ProvenanceChip,
    id: &str,
    expanded: bool,
    on_toggle: Toggle,
    on_copy: OnCopy,
) -> ChipView<State, Action>
where
    State: 'static,
    Action: cambium::Action + 'static,
    Toggle: Fn(&mut State) + 'static,
    OnCopy: Fn(&mut State, String) -> Option<Action> + 'static,
{
    let summary = chip.summary();
    let line = (!summary.is_empty() || chip.badge.is_some()).then(|| {
        el::<_, State, Action>(
            "div",
            (
                (!summary.is_empty()).then(|| {
                    el::<_, State, Action>("span", summary.clone())
                        .attr("class", "provenance-summary")
                }),
                chip.badge.map(|badge| {
                    el::<_, State, Action>("span", badge.label().to_string())
                        .attr("class", "provenance-badge")
                        .attr("data-provenance-badge", badge.label())
                }),
            ),
        )
        .attr("class", "provenance-line")
    });
    let copy = chip.citation.clone().map(|citation| {
        button(
            "Copy citation",
            move |state: &mut State, _click: PointerClick| on_copy(state, citation.clone()),
        )
        .attr("class", "shell-control")
        .attr("data-key", "provenance-copy")
    });
    let rows: Option<Vec<_>> = expanded.then(|| {
        chip.evidence
            .iter()
            .map(|(key, value)| {
                el::<_, State, Action>(
                    "div",
                    (
                        el::<_, State, Action>("span", key.clone())
                            .attr("class", "provenance-evidence-key"),
                        el::<_, State, Action>("span", value.clone())
                            .attr("class", "provenance-evidence-value"),
                    ),
                )
                .attr("class", "provenance-evidence-row")
            })
            .collect()
    });
    let disclosure = (!chip.evidence.is_empty()).then(|| {
        disclosure_with(
            &DisclosureState::new(id, EVIDENCE_LABEL).expanded(expanded),
            EVIDENCE_LABEL.to_string(),
            rows,
            on_toggle,
        )
    });
    Box::new(
        el::<_, State, Action>("div", (line, copy, disclosure))
            .attr("class", "provenance-chip")
            .attr("aria-label", "Provenance"),
    )
}
