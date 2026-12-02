// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Tile commands the browser chords run (synthesis plan D12 to D14).

use uuid::Uuid;

use super::App;
use crate::action::{Action, Effect};
use crate::surface::FocusTarget;

impl App {
    /// Open the Omnibar, remembering a focused page so its address is edited
    /// in place. Reopening an open line keeps the page it started from.
    pub(super) fn open_address_line(&mut self, command: bool) -> Vec<Effect> {
        let page = match self.focus {
            FocusTarget::Content { .. } => Some(self.focus),
            FocusTarget::Chrome => self.omnibar.page,
            _ => None,
        };
        let effects = self.open_omnibar(command);
        if !command {
            self.omnibar.page = page;
        }
        effects
    }

    /// Open the Omnibar for an address that gets its own tile.
    pub(super) fn open_new_tile(&mut self) -> Vec<Effect> {
        let effects = self.open_omnibar(false);
        self.omnibar.new_tile = true;
        effects
    }

    /// The page `owner`'s Workbench shows now: what the pane itself published,
    /// before the selection of the Map it follows.
    pub(super) fn active_tile(&self, owner: crate::panes::PaneId) -> Option<Uuid> {
        self.pane_context
            .resolve_context(
                owner,
                &crate::panes::ContextBinding::Own,
                crate::panes::SourceSelector::Graph,
            )
            .and_then(|context| context.member)
            .or_else(|| self.follower_context(owner).and_then(|context| context.member))
            .or_else(|| self.graph_pane_focused_member(owner))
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
        match neighbour(&order, self.active_tile(owner), back) {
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

    #[test]
    fn a_typed_address_replaces_the_focused_page_in_its_own_node() {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://first.test/".into()));
        let member = app.graph_runtimes.focused_member().unwrap();
        let count = app.graph_runtimes.graph().node_count();
        let focus = FocusTarget::Content {
            node: member,
            appearance: crate::surface::SurfaceId::content(member),
        };
        app.focus = focus;
        app.update(Action::OmnibarOpen { command: false });
        assert_eq!(app.omnibar.page, Some(focus));
        app.update(Action::OmnibarInsert("https://second.test/".into()));
        let effects = app.update(Action::OmnibarCommit);

        let graph = app.graph_runtimes.graph();
        assert_eq!(graph.node_count(), count, "no node is added");
        assert_eq!(graph.get_node_by_id(member).unwrap().1.url(), "https://second.test/");
        assert!(effects.iter().any(|effect| matches!(effect,
            Effect::FetchPage { node, url, .. } if *node == member && url == "https://second.test/")));
        assert_eq!(app.focus, focus, "focus returns to the page");
        assert!(app.focused_can_back(), "Back returns to the page left behind");

        app.focus = FocusTarget::Graph(app.default_graph_pane());
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarInsert("https://third.test/".into()));
        app.update(Action::OmnibarCommit);
        assert_eq!(app.graph_runtimes.graph().node_count(), count + 1, "from Map it adds a node");
    }
}
