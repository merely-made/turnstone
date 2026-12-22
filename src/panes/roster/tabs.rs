use cambium::{GridColumn, GridSpec, PointerClick, ShellSlot, data_grid_with, el, on_click};
use incipit::roster::RosterTab;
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

struct Cell<'a> {
    text: std::borrow::Cow<'a, str>,
    opens: Option<(Uuid, &'a str)>,
}

impl<'a> Cell<'a> {
    fn text(text: impl Into<std::borrow::Cow<'a, str>>) -> Self {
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

impl<B> RosterState<B> {
    fn cell(&self, tab: RosterTab, row: usize, col: usize) -> Cell<'_> {
        match tab {
            RosterTab::Nodes => {
                let r = &self.rows[row];
                Cell::link(if col == 0 { &r.title } else { &r.url }, r.member, &r.url)
            },
            RosterTab::Links => {
                let r = &self.links[row];
                match col {
                    0 => Cell::link(&r.source_title, r.from, &r.source_url),
                    1 => Cell::link(&r.kind_label, r.to, &r.target_url),
                    _ => Cell::link(&r.target_title, r.to, &r.target_url),
                }
            },
            RosterTab::Fields => {
                let r = &self.fields[row];
                match col {
                    0 if r.hidden => Cell::text(format!("{} (inactive)", r.name)),
                    0 => Cell::text(r.name.as_str()),
                    1 => Cell::text(r.rule_label.as_str()),
                    _ => Cell::text(r.extent_label.as_str()),
                }
            },
            RosterTab::Subgraphs => {
                let r = &self.subgraphs.as_deref().unwrap_or_default()[row];
                match col {
                    0 => Cell::text(r.name.as_str()),
                    1 => Cell::text(r.source.as_str()),
                    _ => Cell::text(r.count.map(|n| n.to_string()).unwrap_or_default()),
                }
            },
        }
    }
}

pub(super) fn grid<B: 'static, A: cambium::Action + 'static>(
    state: &RosterState<B>,
    navigate: fn(RosterTarget) -> A,
) -> ShellSlot<RosterState<B>, A> {
    let index = state.tabs.selected.min(RosterTab::ALL.len() - 1);
    let tab = RosterTab::ALL[index];
    let width = state.viewport_w;
    let (fields, spec, total): (&'static [&str], _, _) = match tab {
        RosterTab::Nodes => (&sort::NODE_FIELDS, roster_spec(width), state.rows.len()),
        RosterTab::Links => (
            &sort::LINK_FIELDS,
            spec(width, ["From", "Relation", "To"], [0.36, 0.28]),
            state.links.len(),
        ),
        RosterTab::Subgraphs => {
            let Some(rows) = &state.subgraphs else {
                return empty("This source does not provide a subgraph index.");
            };
            (
                &["subgraph", "binding", "members"],
                spec(width, ["Subgraph", "Source", "Members"], [0.36, 0.38]),
                rows.len(),
            )
        },
        RosterTab::Fields => (
            &sort::FIELD_FIELDS,
            spec(width, ["Field", "Rule", "Extent"], [0.38, 0.32]),
            state.fields.len(),
        ),
    };
    if total == 0 && tab != RosterTab::Nodes {
        return empty(tab.empty_label());
    }
    let keys = &state.sorts[index];
    let order = sort::order(keys, fields, total, |row, col| {
        state.cell(tab, row, col).text.into_owned()
    });
    let source = state.source;
    data_grid_with(
        &spec,
        total,
        (state.viewport_h - cambium::ShellMetrics::DOCUMENT_ROW_HEIGHT).max(0.0),
        0.0,
        |row, col| {
            let value = state.cell(tab, order[row], col);
            let current = matches!(tab, RosterTab::Nodes)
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
            if let Some((member, url)) = value.opens {
                let url = url.to_owned();
                Box::new(on_click(
                    cell,
                    move |_: &mut RosterState<B>, _: PointerClick| {
                        navigate(RosterTarget {
                            source,
                            member,
                            url: url.clone(),
                        })
                    },
                ))
            } else {
                Box::new(cell)
            }
        },
        move |s: &mut RosterState<B>, col| sort::press(&mut s.sorts[index], fields, col),
        |row| {
            let selected = match tab {
                RosterTab::Nodes => state.rows[order[row]].selected,
                RosterTab::Links => state.links[order[row]].selected,
                RosterTab::Fields | RosterTab::Subgraphs => false,
            };
            selected.then(|| "grid-row-selected".to_owned())
        },
        &sort::options(keys, fields),
        |_: &mut RosterState<B>, _: cambium::KeyEvent| {},
    )
}
