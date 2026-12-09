// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Header-click sorting for the Roster's grid tabs, with the projection
//! table's rule: a click sorts by that column, a second click flips it.

use std::collections::BTreeMap;

use cambium::GridOptions;
use scenograph::SortKey;
use scenograph::dataset::ProjectionValue;

/// The sort keys of one grid tab, by column field name.
pub(super) type TabSort = Vec<SortKey>;

/// Column field names, in column order, for each sortable tab.
pub(super) const NODE_FIELDS: [&str; 2] = ["node", "address"];
pub(super) const LINK_FIELDS: [&str; 3] = ["from", "relation", "to"];
pub(super) const FIELD_FIELDS: [&str; 3] = ["field", "rule", "extent"];

/// A header pressed: sort by its column, or flip it where it already leads.
pub(super) fn press(keys: &mut TabSort, fields: &[&str], col: usize) {
    if let Some(field) = fields.get(col) {
        *keys = scenograph::sort::header_click(keys, field);
    }
}

/// The display order of `rows` rows under `keys`, as indices into the
/// source rows; ties keep the source order.
pub(super) fn order(
    keys: &[SortKey],
    fields: &[&str],
    rows: usize,
    text: impl Fn(usize, usize) -> String,
) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows).collect();
    if keys.is_empty() {
        return order;
    }
    let values: Vec<BTreeMap<String, ProjectionValue>> = (0..rows)
        .map(|row| {
            fields
                .iter()
                .enumerate()
                .map(|(col, field)| (field.to_string(), ProjectionValue::Text(text(row, col))))
                .collect()
        })
        .collect();
    order.sort_by(|a, b| scenograph::sort::compare(keys, &values[*a], &values[*b]));
    order
}

/// The grid's sort marks for `keys`.
pub(super) fn options(keys: &[SortKey], fields: &[&str]) -> GridOptions {
    let sort_keys: Vec<(usize, bool)> = keys
        .iter()
        .filter_map(|key| Some((fields.iter().position(|f| *f == key.field)?, key.descending)))
        .collect();
    GridOptions {
        sorted: sort_keys.first().copied(),
        sort_keys,
        ..GridOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_sorts_then_flips_and_ties_keep_graph_order() {
        let rows = [("b", "2"), ("a", "9"), ("b", "1"), ("c", "0")];
        let text = |row: usize, col: usize| {
            let (name, address) = rows[row];
            (if col == 0 { name } else { address }).to_string()
        };
        let mut keys = TabSort::new();
        assert_eq!(order(&keys, &NODE_FIELDS, 4, text), vec![0, 1, 2, 3]);

        press(&mut keys, &NODE_FIELDS, 0);
        assert_eq!(order(&keys, &NODE_FIELDS, 4, text), vec![1, 0, 2, 3]);
        assert_eq!(options(&keys, &NODE_FIELDS).sorted, Some((0, false)));

        press(&mut keys, &NODE_FIELDS, 0);
        assert_eq!(order(&keys, &NODE_FIELDS, 4, text), vec![3, 0, 2, 1]);
        assert_eq!(options(&keys, &NODE_FIELDS).sorted, Some((0, true)));

        press(&mut keys, &NODE_FIELDS, 1);
        assert_eq!(order(&keys, &NODE_FIELDS, 4, text), vec![3, 2, 0, 1]);
        assert_eq!(options(&keys, &NODE_FIELDS).sorted, Some((1, false)));
    }
}
