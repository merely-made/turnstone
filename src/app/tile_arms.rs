// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Tile commands the browser chords run (synthesis plan D12 to D14).

use uuid::Uuid;

use super::App;
use crate::action::{Action, Effect};

impl App {
    /// Open the Omnibar for an address that gets its own tile.
    pub(super) fn open_new_tile(&mut self) -> Vec<Effect> {
        let effects = self.open_omnibar(false);
        self.omnibar.new_tile = true;
        effects
    }

    /// Activate the tile after (or before) the active one in layout order.
    pub(super) fn cycle_tile(&mut self, back: bool) -> Vec<Effect> {
        let Some(owner) = self.workbench_owner_pane() else {
            return vec![Effect::Redraw];
        };
        let order = self
            .workbench_for_pane(owner)
            .map(platen::Workbench::open_members)
            .unwrap_or_default();
        let active = self
            .follower_context(owner)
            .and_then(|context| context.member)
            .or_else(|| self.graph_pane_focused_member(owner));
        match neighbour(&order, active, back) {
            Some(member) => self.update(Action::WorkbenchActivate(member)),
            None => vec![Effect::Redraw],
        }
    }
}

/// The entry beside `active`, wrapping; the first when `active` is not listed.
fn neighbour(order: &[Uuid], active: Option<Uuid>, back: bool) -> Option<Uuid> {
    let len = order.len();
    let Some(index) = active.and_then(|active| order.iter().position(|member| *member == active))
    else {
        return order.first().copied();
    };
    let step = if back { len - 1 } else { 1 };
    (len > 1).then(|| order[(index + step) % len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_neighbour_wraps_both_ways_and_a_lone_tile_has_none() {
        let [a, b, c] = [1, 2, 3].map(Uuid::from_u128);
        let order = [a, b, c];
        assert_eq!(neighbour(&order, Some(a), false), Some(b));
        assert_eq!(neighbour(&order, Some(c), false), Some(a));
        assert_eq!(neighbour(&order, Some(a), true), Some(c));
        assert_eq!(neighbour(&order, None, false), Some(a));
        assert_eq!(neighbour(&[a], Some(a), false), None);
        assert_eq!(neighbour(&[], Some(a), false), None);
    }

    #[test]
    fn next_tile_walks_layout_order_and_new_tile_marks_the_omnibar() {
        let mut app = App::test_stub();
        app.update(Action::NextTile);
        app.update(Action::NewTile);
        assert!(app.omnibar.open && app.omnibar.new_tile);
        app.update(Action::OmnibarClose);
        app.update(Action::OmnibarOpen { command: false });
        assert!(!app.omnibar.new_tile, "a plain open does not inherit Ctrl+T");
    }
}
