// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The band a tile's Ask shows above its page. A click gives the Ask the
/// keys; the page below it stays visible and keeps its own size.
pub(super) fn ask_band(state: &WorkbenchState, index: usize) -> WbView {
    let cell = &state.cells[index];
    let Some(band) = &cell.ask else {
        return Box::new(el("div", ()).attr("style", "display:none;"));
    };
    let anchor = band.anchor;
    let mut rows: Vec<WbView> = Vec::new();
    for (row, text) in band.lines.iter().enumerate() {
        let mut parts: Vec<WbView> = vec![Box::new(
            el::<_, WorkbenchState, ()>("span", text.clone()).attr("class", "ask-text"),
        )];
        if row == 0
            && let Some(count) = &band.count
        {
            parts.push(Box::new(
                el::<_, WorkbenchState, ()>("span", count.clone()).attr("class", "ask-count"),
            ));
        }
        rows.push(Box::new(el::<_, WorkbenchState, ()>("div", parts).attr(
            "class",
            if row == 0 {
                "ask-row ask-prompt"
            } else {
                "ask-row"
            },
        )));
    }
    if let Some((before, after)) = band.line_at_caret() {
        let mut parts: Vec<WbView> = vec![Box::new(
            el::<_, WorkbenchState, ()>("span", before.to_string()).attr("class", "ask-text"),
        )];
        if let Some(preedit) = &band.preedit {
            parts.push(Box::new(
                el::<_, WorkbenchState, ()>("span", preedit.clone()).attr("class", "ask-preedit"),
            ));
        }
        if band.focused {
            parts.push(Box::new(
                el::<_, WorkbenchState, ()>("span", ()).attr("class", "ask-caret"),
            ));
        }
        parts.push(Box::new(
            el::<_, WorkbenchState, ()>("span", after.to_string()).attr("class", "ask-text"),
        ));
        rows.push(Box::new(
            el::<_, WorkbenchState, ()>("div", parts)
                .attr("class", "ask-row ask-line")
                .attr("role", "textbox")
                .attr(
                    "aria-label",
                    band.lines.first().cloned().unwrap_or_default(),
                ),
        ));
    }
    rows.extend(super::ask_band_decision::decision_rows(band));
    if let Some(error) = &band.error {
        rows.push(Box::new(
            el::<_, WorkbenchState, ()>("div", error.clone())
                .attr("class", "ask-row ask-error")
                .attr("role", "alert"),
        ));
    }
    Box::new(cambium::on_click(
        el::<_, WorkbenchState, ()>("div", rows)
            .attr(
                "class",
                if band.focused {
                    "ask-band ask-focused"
                } else {
                    "ask-band"
                },
            )
            .attr("role", "group")
            .attr("aria-label", band.spoken())
            .attr("data-ask", band.name),
        move |state: &mut WorkbenchState, _: PointerClick| {
            state
                .read_actions
                .push(crate::action::Action::Ask(crate::ask::AskAction::Focus(
                    anchor,
                )));
        },
    ))
}
