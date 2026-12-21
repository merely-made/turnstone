use cambium::{GridColumn, GridSpec, PointerClick, data_grid_with, el, on_click};
use incipit::roster::RosterTab;

use super::{RosterAction, RosterState, RosterView, sort};

const MIN_COLUMN: f32 = 60.0;
const LINK_SHARES: [f32; 2] = [0.36, 0.28];
const FIELD_SHARES: [f32; 2] = [0.38, 0.32];

type Cell = (String, Option<String>);

fn spec(viewport_w: f32, titles: [&str; 3], shares: [f32; 2]) -> GridSpec {
    let width = if viewport_w.is_finite() { viewport_w } else { 0.0 };
    let first = (width * shares[0]).floor().max(MIN_COLUMN);
    let second = (width * shares[1]).floor().max(MIN_COLUMN);
    let third = (width - first - second).max(MIN_COLUMN);
    GridSpec {
        columns: titles
            .into_iter()
            .zip([first, second, third])
            .map(|(title, width)| GridColumn::new(title, width))
            .collect(),
        ..super::roster_spec(viewport_w)
    }
}

pub(super) fn empty(message: &str) -> RosterView {
    Box::new(
        el::<_, RosterState, RosterAction>("div", message.to_string()).attr("class", "pane-empty"),
    )
}

struct Tab {
    index: usize,
    fields: &'static [&'static str; 3],
}

#[allow(clippy::too_many_arguments)]
fn three_column(
    state: &RosterState,
    tab: Tab,
    empty_label: &str,
    titles: [&str; 3],
    shares: [f32; 2],
    total: usize,
    cell: impl Fn(usize, usize) -> Option<Cell>,
    selected: impl Fn(usize) -> bool,
) -> RosterView {
    if total == 0 {
        return empty(empty_label);
    }
    let keys = &state.sorts[tab.index];
    let order = sort::order(keys, tab.fields, total, |row, col| {
        cell(row, col).map(|(text, _)| text).unwrap_or_default()
    });
    let (index, fields) = (tab.index, tab.fields);
    data_grid_with(
        &spec(state.viewport_w, titles, shares),
        total,
        (state.viewport_h - crate::ui::TABLIST_HEIGHT).max(0.0),
        0.0,
        |row, col| {
            let (text, opens) = cell(order[row], col).unwrap_or_default();
            let cell = el::<_, RosterState, RosterAction>("div", text).attr("class", "roster-cell");
            match opens {
                Some(url) => Box::new(on_click(
                    cell,
                    move |_state: &mut RosterState, _click: PointerClick| {
                        RosterAction::Navigate(url.clone())
                    },
                )) as RosterView,
                None => Box::new(cell) as RosterView,
            }
        },
        move |state: &mut RosterState, col: usize| sort::press(&mut state.sorts[index], fields, col),
        |row| selected(order[row]).then(|| "grid-row-selected".to_string()),
        &sort::options(keys, fields),
        |_: &mut RosterState, _: cambium::KeyEvent| {},
    )
}

pub(super) fn links_tab(state: &RosterState) -> RosterView {
    let rows = &state.links;
    three_column(
        state,
        Tab {
            index: 1,
            fields: &sort::LINK_FIELDS,
        },
        RosterTab::Links.empty_label(),
        ["From", "Relation", "To"],
        LINK_SHARES,
        rows.len(),
        |row, col| {
            let link = rows.get(row)?;
            Some(match col {
                0 => (link.from_title.clone(), Some(link.from_url.clone())),
                1 => (link.relation.clone(), Some(link.to_url.clone())),
                _ => (link.to_title.clone(), Some(link.to_url.clone())),
            })
        },
        |row| rows.get(row).is_some_and(|link| link.selected),
    )
}

pub(super) fn fields_tab(state: &RosterState) -> RosterView {
    let rows = &state.fields;
    three_column(
        state,
        Tab {
            index: 3,
            fields: &sort::FIELD_FIELDS,
        },
        RosterTab::Fields.empty_label(),
        ["Field", "Rule", "Extent"],
        FIELD_SHARES,
        rows.len(),
        |row, col| {
            let field = rows.get(row)?;
            let text = match col {
                0 if field.hidden => format!("{} (inactive)", field.name),
                0 => field.name.clone(),
                1 => field.rule.clone(),
                _ => field.extent.clone(),
            };
            Some((text, None))
        },
        |_| false,
    )
}

pub(super) fn subgraphs_tab(state: &RosterState) -> RosterView {
    let rows = &state.subgraphs;
    three_column(
        state,
        Tab {
            index: 2,
            fields: &["subgraph", "binding", "members"],
        },
        RosterTab::Subgraphs.empty_label(),
        ["Subgraph", "Source", "Members"],
        [0.36, 0.38],
        rows.len(),
        |row, col| {
            let entry = rows.get(row)?;
            let value = match col {
                0 => entry.name.clone(),
                1 => entry.source.clone(),
                _ => entry.count.map(|n| n.to_string()).unwrap_or_default(),
            };
            Some((value, None))
        },
        |_| false,
    )
}
