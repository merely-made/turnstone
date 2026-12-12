// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A host page that draws its own inspector (mer3ly site, 2026-12-12: "the
//! canvas only draws the graph; the list and the selected project are page
//! HTML"). The host opts in on the `<graphshell-tree>` element:
//!
//! - `data-panel="host"`: no docked inspector; the canvas takes the width.
//! - `data-labels="rest"`: the grammar captions every node at rest.
//! - `data-territory="off"`: no territory field beneath the graph.
//!
//! Selection goes out as attributes on the element, `data-selected` (occurrence
//! ids, space-separated, in id order) and `data-inspected`, followed by a
//! bubbling `graphshell-selection` event. Requests come in through one
//! attribute, `data-host-request`, which the tree reads and removes each
//! frame: `select <id>…` (replace the selection; the first id is inspected),
//! `inspect <id>`, `clear`, `fit` or `fit-selection`. An unknown request is
//! refused into `data-host-request-error`, never guessed at.
use super::*;

/// Whether the host draws the inspector itself.
pub(super) fn active(page: &TreePage) -> bool {
    page.presenter.is_some() && page.root.get_attribute("data-panel").as_deref() == Some("host")
}

/// Keep the canvas's presentation flags where the host asked for them. A
/// canvas rebuilt from a new revision starts from the defaults, so this runs
/// every frame and only writes on a difference.
pub(super) fn hold_flags(shared: &Shared) {
    let root = &shared.root;
    let territory = root.get_attribute("data-territory").as_deref() != Some("off");
    let at_rest = root.get_attribute("data-labels").as_deref() == Some("rest");
    let mut canvas = shared.canvas.borrow_mut();
    if canvas.territory_field() != territory {
        canvas.set_territory_field(territory);
        shared.dirty.set(true);
    }
    if canvas.grammar_labels_at_rest() != at_rest {
        canvas.set_grammar_labels_at_rest(at_rest);
        shared.dirty.set(true);
    }
    // The web has no system fonts: captions shape with the page's sans face.
    if !canvas.has_node_font() {
        if let Some(font) = super::page_fonts().into_iter().next() {
            canvas.set_node_font(font.bytes);
            shared.dirty.set(true);
        }
    }
    // Captions at rest stay readable when the fit zooms far out.
    let min_px = at_rest.then_some(12.0);
    if canvas.caption_min_px() != min_px {
        canvas.set_caption_min_px(min_px);
        shared.dirty.set(true);
    }
    // A host chasing captions it cannot see asks with `data-probe`.
    if root.has_attribute("data-probe") {
        let _ = root.set_attribute("data-probe-out", &canvas.caption_report());
    }
}

/// What the host last heard, so the event fires on change only.
fn published(page: &TreePage) -> Option<(String, String)> {
    let pane = page.presenter.as_ref()?;
    let selected = pane
        .model
        .selected
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    Some((selected, pane.model.inspected.clone().unwrap_or_default()))
}

/// Report the selection to the host when it changed.
pub(super) fn publish(page: &TreePage) {
    let Some((selected, inspected)) = published(page) else {
        return;
    };
    let root = &page.root;
    if root.get_attribute("data-selected").as_deref() == Some(selected.as_str())
        && root.get_attribute("data-inspected").unwrap_or_default() == inspected
    {
        return;
    }
    let _ = root.set_attribute("data-selected", &selected);
    if inspected.is_empty() {
        let _ = root.remove_attribute("data-inspected");
    } else {
        let _ = root.set_attribute("data-inspected", &inspected);
    }
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    if let Ok(event) = web_sys::Event::new_with_event_init_dict("graphshell-selection", &init) {
        let _ = root.dispatch_event(&event);
    }
}

/// A host request, parsed.
#[derive(Debug, PartialEq)]
enum Request {
    Select(Vec<String>),
    Inspect(String),
    Clear,
    Fit,
    FitSelection,
}

fn parse(text: &str) -> Result<Request, String> {
    let mut words = text.split_whitespace();
    let verb = words.next().unwrap_or_default();
    let ids: Vec<String> = words.map(str::to_owned).collect();
    match (verb, ids.len()) {
        ("select", _) => Ok(Request::Select(ids)),
        ("inspect", 1) => Ok(Request::Inspect(ids[0].clone())),
        ("clear", 0) => Ok(Request::Clear),
        ("fit", 0) => Ok(Request::Fit),
        ("fit-selection", 0) => Ok(Request::FitSelection),
        _ => Err(format!("Unsupported host request: {text}")),
    }
}

/// Take a pending request off the element, if any.
pub(super) fn take(root: &Element) -> Option<String> {
    let request = root.get_attribute("data-host-request")?;
    let _ = root.remove_attribute("data-host-request");
    Some(request)
}

/// Apply a request the host left on the element.
pub(super) fn apply(page: &mut TreePage, text: &str) {
    let _ = page.root.remove_attribute("data-host-request-error");
    let request = match parse(text) {
        Ok(request) => request,
        Err(error) => {
            let _ = page.root.set_attribute("data-host-request-error", &error);
            return;
        },
    };
    let fit = match request {
        Request::Fit => Some(CanvasCommand::FitVisible),
        Request::FitSelection => Some(CanvasCommand::FitSelection),
        _ => None,
    };
    if let Some(command) = fit {
        command.apply(&mut *page.shared.canvas.borrow_mut(), page.shared.size.get());
        page.shared.dirty.set(true);
        return;
    }
    let Some(pane) = &mut page.presenter else {
        return;
    };
    let outcome = match request {
        Request::Select(ids) => {
            pane.model.clear();
            ids.iter().try_for_each(|id| pane.model.toggle(id)).and_then(|()| {
                ids.first().map_or(Ok(()), |id| pane.model.inspect(id))
            })
        },
        Request::Inspect(id) => pane.model.inspect(&id),
        Request::Clear => {
            pane.model.clear();
            Ok(())
        },
        Request::Fit | Request::FitSelection => Ok(()),
    };
    if let Err(error) = outcome {
        let _ = page.root.set_attribute("data-host-request-error", &error);
    }
    page.restore_host_selection();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_parse_strictly() {
        assert_eq!(
            parse("select mere genet"),
            Ok(Request::Select(vec!["mere".into(), "genet".into()]))
        );
        assert_eq!(parse("select"), Ok(Request::Select(Vec::new())));
        assert_eq!(parse("inspect mere"), Ok(Request::Inspect("mere".into())));
        assert_eq!(parse(" clear "), Ok(Request::Clear));
        assert_eq!(parse("fit"), Ok(Request::Fit));
        assert_eq!(parse("fit-selection"), Ok(Request::FitSelection));
        assert!(parse("inspect").is_err());
        assert!(parse("inspect a b").is_err());
        assert!(parse("fit now").is_err());
        assert!(parse("zoom 2").is_err());
    }
}
