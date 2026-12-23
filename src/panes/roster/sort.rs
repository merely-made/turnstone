use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use cambium::GridOptions;
use scenograph::SortKey;

pub(super) type TabSort = Vec<SortKey>;

pub(super) const NODE_FIELDS: [&str; 2] = ["node", "address"];
pub(super) const LINK_FIELDS: [&str; 3] = ["from", "relation", "to"];
pub(super) const FIELD_FIELDS: [&str; 3] = ["field", "rule", "extent"];
pub(super) const SUBGRAPH_FIELDS: [&str; 3] = ["subgraph", "binding", "members"];

#[derive(Clone)]
pub(super) struct RowOrder(Option<Rc<[usize]>>);

impl RowOrder {
    pub(super) fn at(&self, row: usize) -> usize {
        self.0.as_ref().map_or(row, |order| order[row])
    }
}

#[derive(Default)]
pub(super) struct SortedTab {
    pub(super) keys: TabSort,
    last: RefCell<Option<(TabSort, u64, usize, RowOrder)>>,
}

impl SortedTab {
    pub(super) fn press(&mut self, fields: &[&str], col: usize) {
        if let Some(field) = fields.get(col) {
            self.keys = scenograph::sort::header_click(&self.keys, field);
        }
    }

    pub(super) fn order<'a>(
        &self,
        fields: &[&str],
        generation: u64,
        rows: usize,
        text: impl Fn(usize, usize) -> Cow<'a, str>,
    ) -> RowOrder {
        if self.keys.is_empty() {
            return RowOrder(None);
        }
        let mut last = self.last.borrow_mut();
        match &*last {
            Some((keys, from, count, order))
                if *keys == self.keys && *from == generation && *count == rows =>
            {
                order.clone()
            },
            _ => {
                let order = RowOrder(Some(sorted(&self.keys, fields, rows, text).into()));
                *last = Some((self.keys.clone(), generation, rows, order.clone()));
                order
            },
        }
    }
}

fn sorted<'a>(
    keys: &[SortKey],
    fields: &[&str],
    rows: usize,
    text: impl Fn(usize, usize) -> Cow<'a, str>,
) -> Vec<usize> {
    let columns: Vec<(bool, Vec<Cow<'a, str>>)> = keys
        .iter()
        .filter_map(|key| {
            let col = fields.iter().position(|field| *field == key.field)?;
            Some((key.descending, (0..rows).map(|row| text(row, col)).collect()))
        })
        .collect();
    let mut order: Vec<usize> = (0..rows).collect();
    order.sort_by(|&a, &b| {
        columns
            .iter()
            .map(|(descending, values)| {
                let order = values[a].cmp(&values[b]);
                if *descending { order.reverse() } else { order }
            })
            .find(|order| order.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    order
}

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
    use std::cell::Cell;

    #[test]
    fn a_header_sorts_then_flips_and_ties_keep_graph_order() {
        let rows = [("b", "2"), ("a", "9"), ("b", "1"), ("c", "0")];
        let read = Cell::new(0);
        let mut tab = SortedTab::default();
        let order = |tab: &SortedTab, generation| {
            let order = tab.order(&NODE_FIELDS, generation, rows.len(), |row, col| {
                read.set(read.get() + 1);
                let (name, address) = rows[row];
                (if col == 0 { name } else { address }).into()
            });
            (0..rows.len()).map(|row| order.at(row)).collect::<Vec<_>>()
        };
        assert_eq!(order(&tab, 1), [0, 1, 2, 3]);
        assert_eq!(read.get(), 0);

        tab.press(&NODE_FIELDS, 0);
        assert_eq!(order(&tab, 1), [1, 0, 2, 3]);
        assert_eq!(options(&tab.keys, &NODE_FIELDS).sorted, Some((0, false)));

        tab.press(&NODE_FIELDS, 0);
        assert_eq!(order(&tab, 1), [3, 0, 2, 1]);
        assert_eq!(options(&tab.keys, &NODE_FIELDS).sorted, Some((0, true)));

        tab.press(&NODE_FIELDS, 1);
        assert_eq!(order(&tab, 1), [3, 2, 0, 1]);
        assert_eq!(options(&tab.keys, &NODE_FIELDS).sorted, Some((1, false)));

        let sorted = read.get();
        assert_eq!(order(&tab, 1), [3, 2, 0, 1]);
        assert_eq!(read.get(), sorted, "unchanged rows are not sorted again");
        assert_eq!(order(&tab, 2), [3, 2, 0, 1]);
        assert_eq!(read.get(), sorted + rows.len());
    }
}
