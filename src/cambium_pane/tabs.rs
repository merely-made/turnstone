// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Grid renderers for Roster's Links, Graphlets, and Fields tabs (synthesis P4).

use cambium::{GridColumn, GridSpec, PointerClick, data_grid, el, on_click};
use incipit::roster::RosterTab;

use super::{RosterAction, RosterState, RosterView};

fn three_col_spec(viewport_w: f32, cols: [&str; 3], weights: [f32; 3]) -> GridSpec {
    let widths = if viewport_w.is_finite() && viewport_w > 180.0 {
        let w0 = (viewport_w * weights[0]).floor().max(64.0);
        let w1 = (viewport_w * weights[1]).floor().max(56.0);
        let w2 = (viewport_w - w0 - w1).max(60.0);
        [w0, w1, w2]
    } else {
        [180.0, 120.0, 180.0]
    };
    GridSpec {
        columns: vec![
            GridColumn::new(cols[0], widths[0]),
            GridColumn::new(cols[1], widths[1]),
            GridColumn::new(cols[2], widths[2]),
        ],
        row_height: 26.0,
        header_height: 28.0,
        overscan: 4,
    }
}

fn empty_tab(message: &str) -> RosterView {
    Box::new(el::<_, RosterState, RosterAction>("div", message.to_string()).attr("class", "pane-empty"))
}

pub(super) fn links_tab(state: &RosterState) -> RosterView {
    if state.links.is_empty() {
        return empty_tab(RosterTab::Links.empty_label());
    }
    let cell_rows = state.links.clone();
    let class_rows = state.links.clone();
    data_grid(
        &three_col_spec(state.viewport_w, ["From", "Relation", "To"], [0.36, 0.28, 0.36]),
        state.links.len(),
        (state.viewport_h - crate::ui::TABLIST_HEIGHT).max(0.0),
        0.0,
        move |row, col| {
            let (text, url) = match cell_rows.get(row) {
                Some(r) if col == 0 => (r.from_title.clone(), r.to_url.clone()),
                Some(r) if col == 1 => (r.relation.clone(), r.to_url.clone()),
                Some(r) => (r.to_title.clone(), r.to_url.clone()),
                None => (String::new(), String::new()),
            };
            Box::new(on_click(
                el::<_, RosterState, RosterAction>("div", text).attr("class", "roster-cell"),
                move |_state: &mut RosterState, _click: PointerClick| {
                    RosterAction::Navigate(url.clone())
                },
            )) as RosterView
        },
        |_state: &mut RosterState, _col: usize| {},
        move |row| {
            class_rows
                .get(row)
                .filter(|r| r.selected)
                .map(|_| "grid-row-selected".to_string())
        },
    )
}

pub(super) fn graphlets_tab(state: &RosterState) -> RosterView {
    if state.graphlets.is_empty() {
        return empty_tab("No graphlets yet");
    }
    let cell_rows = state.graphlets.clone();
    let class_rows = state.graphlets.clone();
    data_grid(
        &three_col_spec(
            state.viewport_w,
            ["Graphlet", "Members", "Scope"],
            [0.50, 0.22, 0.28],
        ),
        state.graphlets.len(),
        (state.viewport_h - crate::ui::TABLIST_HEIGHT).max(0.0),
        0.0,
        move |row, col| {
            let (text, url) = match cell_rows.get(row) {
                Some(r) if col == 0 => (r.label.clone(), r.lead_url.clone()),
                Some(r) if col == 1 => (r.members.to_string(), r.lead_url.clone()),
                Some(r) => (r.scope.clone(), r.lead_url.clone()),
                None => (String::new(), String::new()),
            };
            Box::new(on_click(
                el::<_, RosterState, RosterAction>("div", text).attr("class", "roster-cell"),
                move |_state: &mut RosterState, _click: PointerClick| {
                    RosterAction::Navigate(url.clone())
                },
            )) as RosterView
        },
        |_state: &mut RosterState, _col: usize| {},
        move |row| {
            class_rows
                .get(row)
                .filter(|r| r.selected)
                .map(|_| "grid-row-selected".to_string())
        },
    )
}

pub(super) fn fields_tab(state: &RosterState) -> RosterView {
    if state.fields.is_empty() {
        return empty_tab(RosterTab::Fields.empty_label());
    }
    let cell_rows = state.fields.clone();
    let class_rows = state.fields.clone();
    data_grid(
        &three_col_spec(state.viewport_w, ["Field", "Rule", "Extent"], [0.38, 0.32, 0.30]),
        state.fields.len(),
        (state.viewport_h - crate::ui::TABLIST_HEIGHT).max(0.0),
        0.0,
        move |row, col| {
            let text = match cell_rows.get(row) {
                Some(r) if col == 0 => {
                    if r.hidden {
                        format!("{} (inactive)", r.name)
                    } else {
                        r.name.clone()
                    }
                },
                Some(r) if col == 1 => r.rule.clone(),
                Some(r) => r.extent.clone(),
                None => String::new(),
            };
            Box::new(el::<_, RosterState, RosterAction>("div", text).attr("class", "roster-cell"))
                as RosterView
        },
        |_state: &mut RosterState, _col: usize| {},
        move |row| {
            class_rows
                .get(row)
                .filter(|r| r.selected)
                .map(|_| "grid-row-selected".to_string())
        },
    )
}
