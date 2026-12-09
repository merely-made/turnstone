// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Ask a window opened (D36): rename a session, a place question, a
//! submission with no page behind it. It paints under the bar of the window
//! that opened it, from the same projection ([`crate::ask::AskBand`]) the
//! tile band and the accessibility tree read.

use super::*;
use crate::ask::AskBand;

#[cfg(test)]
#[path = "window_ask_band_tests.rs"]
mod tests;

/// The band's height in layout pixels at `zoom`.
pub(super) fn window_ask_height(band: &AskBand, zoom: f32) -> f32 {
    band.height() * zoom
}

fn row(class: &'static str, parts: Vec<ChromeView>) -> ChromeView {
    Box::new(el::<_, ChromeState, ChromeIntent>("div", parts).attr("class", class))
}

fn span(class: &'static str, text: String) -> ChromeView {
    Box::new(el::<_, ChromeState, ChromeIntent>("span", text).attr("class", class))
}

/// Add the window's Ask, `top` layout pixels down, when one waits in `slot`.
/// A click on it gives it the keys.
pub(super) fn append_window_ask(
    state: &ChromeState,
    width: f32,
    slot: usize,
    top: f32,
    children: &mut Vec<ChromeView>,
) {
    let Some(band) = state.window_asks.get(&slot) else {
        return;
    };
    let anchor = band.anchor;
    let mut rows: Vec<ChromeView> = Vec::new();
    for (index, text) in band.lines.iter().enumerate() {
        let mut parts = vec![span("ask-text", text.clone())];
        if index == 0
            && let Some(count) = &band.count
        {
            parts.push(span("ask-count", count.clone()));
        }
        rows.push(row(
            if index == 0 {
                "ask-row ask-prompt"
            } else {
                "ask-row"
            },
            parts,
        ));
    }
    if let Some((before, after)) = band.line_at_caret() {
        let mut parts = vec![span("ask-text", before.to_string())];
        if let Some(preedit) = &band.preedit {
            parts.push(span("ask-preedit", preedit.clone()));
        }
        if band.focused {
            parts.push(span("ask-caret", String::new()));
        }
        parts.push(span("ask-text", after.to_string()));
        rows.push(Box::new(
            el::<_, ChromeState, ChromeIntent>("div", parts)
                .attr("class", "ask-row ask-line")
                .attr("role", "textbox")
                .attr("aria-label", band.lines.first().cloned().unwrap_or_default()),
        ));
    }
    if let Some(error) = &band.error {
        rows.push(Box::new(
            el::<_, ChromeState, ChromeIntent>("div", error.clone())
                .attr("class", "ask-row ask-error")
                .attr("role", "alert"),
        ));
    }
    let height = window_ask_height(band, state.zoom);
    children.push(Box::new(on_click(
        el::<_, ChromeState, ChromeIntent>("div", rows)
            .attr(
                "class",
                if band.focused {
                    "window-ask ask-focused"
                } else {
                    "window-ask"
                },
            )
            .attr("role", "group")
            .attr("aria-label", band.spoken())
            .attr("data-ask", band.name)
            .attr(
                "style",
                format!("transform: translate(0px, {top}px); width: {width}px; height: {height}px;"),
            ),
        move |_state: &mut ChromeState, _click: PointerClick| ChromeIntent::Ask(anchor),
    )));
}
