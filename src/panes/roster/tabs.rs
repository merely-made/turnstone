use cambium::{
    GridColumn, GridOptions, GridSpec, Key, KeyEvent, NamedKey, PointerClick, ShellSlot,
    WheelEvent, data_grid_with, el, on_click, on_key, on_wheel,
};
use incipit::roster::RosterTab;
use std::borrow::Cow;
use uuid::Uuid;

use super::{RosterState, RosterTarget, roster_spec, sort};

pub(super) fn empty<S: 'static, A: 'static>(message: &str) -> ShellSlot<S, A> {
    Box::new(el::<_, S, A>("div", message.to_owned()).attr("class", "pane-empty"))
}

fn spec(width: f32, titles: [&str; 3], shares: [f32; 2]) -> GridSpec {
    let width = if width.is_finite() { width } else { 0.0 };
    let first = (width * shares[0]).floor().max(60.0);
    let second = (width * shares[1]).floor().max(60.0);
    let third = (width - first - second).max(60.0);
    GridSpec {
        columns: titles
            .into_iter()
            .zip([first, second, third])
            .map(|(title, width)| GridColumn::new(title, width))
            .collect(),
        ..roster_spec(width)
    }
}

fn layout(tab: RosterTab, width: f32) -> (&'static [&'static str], GridSpec) {
    match tab {
        RosterTab::Nodes => (&sort::NODE_FIELDS, roster_spec(width)),
        RosterTab::Links => (
            &sort::LINK_FIELDS,
            spec(width, ["From", "Relation", "To"], [0.36, 0.28]),
        ),
        RosterTab::Subgraphs => (
            &sort::SUBGRAPH_FIELDS,
            spec(width, ["Subgraph", "Source", "Members"], [0.36, 0.38]),
        ),
        RosterTab::Fields => (
            &sort::FIELD_FIELDS,
            spec(width, ["Field", "Rule", "Extent"], [0.38, 0.32]),
        ),
    }
}

struct Cell<'a> {
    text: Cow<'a, str>,
    opens: Option<(Uuid, &'a str)>,
}

impl<'a> Cell<'a> {
    fn text(text: impl Into<Cow<'a, str>>) -> Self {
        Self {
            text: text.into(),
            opens: None,
        }
    }
    fn link(text: &'a str, member: Uuid, url: &'a str) -> Self {
        Self {
            text: text.into(),
            opens: Some((member, url)),
        }
    }
}

fn row<T>(rows: &Option<Vec<T>>, row: usize) -> &T {
    &rows.as_deref().unwrap_or_default()[row]
}

impl<B> RosterState<B> {
    fn cell(&self, tab: RosterTab, at: usize, col: usize) -> Cell<'_> {
        match tab {
            RosterTab::Nodes => {
                let r = row(&self.rows.nodes, at);
                Cell::link(if col == 0 { &r.title } else { &r.url }, r.member, &r.url)
            },
            RosterTab::Links => {
                let r = row(&self.rows.links, at);
                match col {
                    0 => Cell::link(&r.source_title, r.from, &r.source_url),
                    1 => Cell::link(r.kind_label, r.to, &r.target_url),
                    _ => Cell::link(&r.target_title, r.to, &r.target_url),
                }
            },
            RosterTab::Fields => {
                let r = row(&self.rows.fields, at);
                match col {
                    0 if r.hidden => Cell::text(format!("{} (inactive)", r.name)),
                    0 => Cell::text(r.name.as_str()),
                    1 => Cell::text(r.rule_label.as_str()),
                    _ => Cell::text(r.extent_label.as_str()),
                }
            },
            RosterTab::Subgraphs => {
                let r = row(&self.rows.subgraphs, at);
                match (col, &r.opens) {
                    (0, Some((member, url))) => Cell::link(&r.name, *member, url),
                    (0, None) => Cell::text(r.name.as_str()),
                    (1, _) => Cell::text(r.source.as_str()),
                    _ => Cell::text(r.count.map(|n| n.to_string()).unwrap_or_default()),
                }
            },
        }
    }

    fn row_is_selected(&self, tab: RosterTab, at: usize) -> bool {
        match tab {
            RosterTab::Nodes => self.selection.holds(row(&self.rows.nodes, at).member),
            RosterTab::Links => {
                let link = row(&self.rows.links, at);
                self.selection.holds(link.from) || self.selection.holds(link.to)
            },
            RosterTab::Fields | RosterTab::Subgraphs => false,
        }
    }

    fn order(&self, tab: RosterTab) -> sort::RowOrder {
        self.sorts[tab as usize].order(
            layout(tab, self.viewport_w).0,
            self.rows.generation(),
            self.row_count(),
            |row, col| self.cell(tab, row, col).text,
        )
    }

    fn target(&self, tab: RosterTab, at: usize, col: usize) -> Option<RosterTarget> {
        let (member, url) = self.cell(tab, at, col).opens?;
        Some(RosterTarget {
            source: self.source,
            member,
            url: url.to_owned(),
        })
    }

    fn press_header(&mut self, tab: RosterTab, fields: &[&str], col: usize) {
        self.sorts[tab as usize].press(fields, col);
        self.places[tab as usize].scroll = 0.0;
        self.focus_cell(None, col);
    }
}

pub(super) fn grid<B: 'static, A: cambium::Action + 'static>(
    state: &RosterState<B>,
    tab: RosterTab,
    navigate: fn(RosterTarget) -> A,
) -> ShellSlot<RosterState<B>, A> {
    if tab == RosterTab::Subgraphs && !state.rows.indexed {
        return empty("This source does not provide a subgraph index.");
    }
    let Some(total) = state.rows.count(tab) else {
        return empty("");
    };
    if total == 0 && tab != RosterTab::Nodes {
        return empty(tab.empty_label());
    }
    let (fields, spec) = layout(tab, state.viewport_w);
    let columns = spec.columns.len();
    let order = state.order(tab);
    let focus = state.grid_focus();
    let focused = focus
        .row
        .filter(|row| *row < total)
        .and_then(|row| state.target(tab, order.at(row), focus.col));
    let body = data_grid_with(
        &spec,
        total,
        state.body_height(),
        state.place().scroll,
        |row, col| {
            let value = state.cell(tab, order.at(row), col);
            let current = tab == RosterTab::Nodes
                && col == 0
                && value
                    .opens
                    .is_some_and(|(member, _)| state.current_page == Some(member));
            let marker = current.then(|| {
                el("span", "").attr("aria-hidden", "true").attr(
                    "style",
                    "position:absolute;left:2px;top:5px;width:8px;height:8px;transform:rotate(45deg);background:#40f2e0;border:1px solid #08212b;pointer-events:none",
                )
            });
            let label = current.then(|| format!("Current page: {}", value.text));
            let cell = el::<_, RosterState<B>, A>("div", (marker, value.text.into_owned()));
            let cell = if let Some(label) = label {
                cell.attr("class", "roster-cell current-page")
                    .attr("style", "position:relative;padding-left:16px")
                    .attr("aria-current", "page")
                    .attr("aria-label", label)
                    .attr("title", "Current page")
            } else {
                cell.attr("class", "roster-cell")
            };
            let target = state.target(tab, order.at(row), col);
            Box::new(on_click(
                cell,
                move |state: &mut RosterState<B>, _: PointerClick| {
                    state.focus_cell(Some(row), col);
                    target.clone().map(navigate)
                },
            ))
        },
        move |state: &mut RosterState<B>, col| state.press_header(tab, fields, col),
        |row| {
            state
                .row_is_selected(tab, order.at(row))
                .then(|| "grid-row-selected".to_owned())
        },
        &GridOptions {
            focus: Some(focus),
            label: Some(tab.label().to_owned()),
            ..sort::options(&state.sorts[tab as usize].keys, fields)
        },
        |_: &mut RosterState<B>, _: KeyEvent| {},
    );
    Box::new(
        on_key(
            on_wheel(
                el("div", body).attr("class", "roster-body"),
                |state: &mut RosterState<B>, event: WheelEvent| {
                    state.scroll_by(event.delta.1);
                    event.prevent_default();
                },
            ),
            move |state: &mut RosterState<B>, event: KeyEvent| {
                if matches!(event.key, Key::Named(NamedKey::Enter)) {
                    return focused.clone().map(navigate);
                }
                state.move_focus(columns, &event);
                None
            },
        )
        .focusable(false),
    )
}
