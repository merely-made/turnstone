use uuid::Uuid;

use super::App;
use crate::action::{Action, Effect};
use crate::surface::FocusTarget;

impl App {
    pub(super) fn open_address_line(&mut self, command: bool) -> Vec<Effect> {
        let focus = self.focus;
        let reopened = focus == FocusTarget::Chrome;
        let held = (!reopened).then(|| self.browser_command_target()).flatten();
        let page = match &held {
            Some((node, _)) => Some(crate::ui::AddressPage { node: *node, focus }),
            None => self.omnibar.page.filter(|_| reopened),
        };
        let effects = self.open_omnibar(command);
        if !command {
            if self.history_page.open {
                self.omnibar.new_tile = true;
                self.omnibar.web = Some(self.web_lane(true));
            } else {
                self.omnibar.page = page;
                self.omnibar.web = Some(self.web_lane(page.is_some()));
                if let Some((_, address)) = held {
                    self.omnibar.hold_address(address);
                    self.recompute_omnibar_suggestions();
                }
            }
        }
        effects
    }

    pub(super) fn open_new_tile(&mut self) -> Vec<Effect> {
        self.open_history_new_tile()
    }

    fn web_lane(&self, from_page: bool) -> crate::ui::web_search::WebLane {
        crate::ui::web_search::WebLane::resolve(&self.shell_chrome_config().omnibar, from_page)
    }

    pub(crate) fn active_tile(&self, owner: crate::panes::PaneId) -> Option<Uuid> {
        let workbench = self.workbench_for_pane(owner)?;
        if let Some(target) = self.reading.active.get(&owner)
            && workbench.has_tile(target.id())
            && workbench.document_for_view(target.id()) == target.member
        {
            return Some(target.id());
        }
        self.pane_context
            .resolve_context(
                owner,
                &crate::panes::ContextBinding::Own,
                crate::panes::SourceSelector::Graph,
            )
            .and_then(|context| context.member)
            .or_else(|| self.follower_context(owner).and_then(|context| context.member))
            .or_else(|| self.graph_pane_focused_member(owner))
            .and_then(|member| workbench.view_for_document(member))
            .or_else(|| workbench.slot_views().find_map(|slot| slot.members.get(slot.active).copied()))
    }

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
        assert_eq!(app.omnibar.page, Some(crate::ui::AddressPage { node: member, focus }));
        app.update(Action::OmnibarInsert("https://second.test/".into()));
        let effects = app.update(Action::OmnibarCommit);

        let graph = app.graph_runtimes.graph();
        assert_eq!(graph.node_count(), count, "no node is added");
        assert_eq!(graph.get_node_by_id(member).unwrap().1.url(), "https://second.test/");
        assert!(effects.iter().any(|effect| matches!(effect,
            Effect::FetchPage { node, url, .. } if *node == member && url == "https://second.test/")));
        assert_eq!(app.focus, focus, "focus returns to the page");
        assert!(app.focused_can_back(), "Back returns to the page left behind");

        let map = FocusTarget::Graph(app.default_graph_pane());
        app.focus = map;
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarInsert("https://third.test/".into()));
        app.update(Action::OmnibarCommit);
        let graph = app.graph_runtimes.graph();
        assert_eq!(graph.node_count(), count, "the selected node is replaced");
        assert_eq!(graph.get_node_by_id(member).unwrap().1.url(), "https://third.test/");
        assert_eq!(app.focus, map, "focus returns to Map");

        app.update(Action::NewTile);
        app.update(Action::OmnibarInsert("https://fourth.test/".into()));
        app.update(Action::OmnibarCommit);
        assert_eq!(app.graph_runtimes.graph().node_count(), count + 1);
    }

    fn web_rows(app: &App) -> Vec<usize> {
        app.omnibar
            .suggestions
            .iter()
            .enumerate()
            .filter(|(_, row)| matches!(row, crate::ui::Suggestion::Web { .. }))
            .map(|(at, _)| at)
            .collect()
    }

    #[test]
    fn plain_text_searches_the_web_from_a_page_and_the_map_from_map() {
        let mut app = App::test_stub();
        let mut chrome = app.shell_chrome_config().clone();
        chrome.omnibar.search = Some("duckduckgo".into());
        app.set_shell_chrome_config(chrome);

        assert!(app.browser_command_target().is_none());
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarInsert("owls".into()));
        assert_eq!(web_rows(&app), vec![app.omnibar.suggestions.len() - 1]);
        app.update(Action::OmnibarClose);

        app.update(Action::OpenAddress("https://first.test/owls".into()));
        let member = app.graph_runtimes.focused_member().unwrap();
        let count = app.graph_runtimes.graph().node_count();

        let focus = FocusTarget::Content {
            node: member,
            appearance: crate::surface::SurfaceId::content(member),
        };
        app.focus = focus;
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarInsert("barn owls".into()));
        assert_eq!(web_rows(&app), vec![0]);
        app.update(Action::OmnibarCommit);
        let graph = app.graph_runtimes.graph();
        assert_eq!(graph.node_count(), count);
        assert_eq!(
            graph.get_node_by_id(member).unwrap().1.url(),
            "https://duckduckgo.com/?q=barn+owls"
        );

        app.focus = focus;
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarInsert("example.test".into()));
        assert!(matches!(app.omnibar.suggestions[0], crate::ui::Suggestion::Go { .. }));
        assert_eq!(web_rows(&app), vec![app.omnibar.suggestions.len() - 1]);
    }

    #[test]
    fn with_no_provider_the_web_row_opens_settings_and_sends_nothing() {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://first.test/".into()));
        let member = app.graph_runtimes.focused_member().unwrap();
        let count = app.graph_runtimes.graph().node_count();
        app.focus = FocusTarget::Content {
            node: member,
            appearance: crate::surface::SurfaceId::content(member),
        };
        app.update(Action::OmnibarOpen { command: false });
        app.update(Action::OmnibarInsert("barn owls".into()));
        assert_eq!(web_rows(&app), vec![0]);
        let panes = app.frisket.iter_leaves().count();
        let effects = app.update(Action::OmnibarCommit);
        assert!(!effects.iter().any(|effect| matches!(effect, Effect::FetchPage { .. })));
        let graph = app.graph_runtimes.graph();
        assert_eq!(graph.node_count(), count);
        assert_eq!(graph.get_node_by_id(member).unwrap().1.url(), "https://first.test/");
        assert!(!app.omnibar.open);
        assert_eq!(app.frisket.iter_leaves().count(), panes + 1, "Settings is summoned");
    }

    #[test]
    fn the_address_line_opens_holding_the_pills_address_selected() {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://first.test/".into()));
        let member = app.graph_runtimes.focused_member().unwrap();
        let focus = FocusTarget::Content {
            node: member,
            appearance: crate::surface::SurfaceId::content(member),
        };
        let open = |app: &mut App| {
            app.update(Action::OmnibarClose);
            app.focus = focus;
            app.update(Action::OmnibarOpen { command: false });
        };
        open(&mut app);
        assert_eq!(app.omnibar.input.selected_text(), "https://first.test/");
        assert!(app.omnibar.suggestions.is_empty(), "quiet until edited");

        app.update(Action::OmnibarInsert("o".into()));
        assert_eq!(app.omnibar.text(), "o");
        assert!(!app.omnibar.input.has_selection());
        assert!(!app.omnibar.suggestions.is_empty());
        app.update(Action::OmnibarEdit(cambium::TextCommand::Undo));
        assert_eq!(app.omnibar.text(), "https://first.test/");
        assert!(!app.omnibar.suggestions.is_empty(), "an edited line keeps its rows");

        open(&mut app);
        app.update(Action::OmnibarEdit(cambium::TextCommand::Backspace));
        assert_eq!(app.omnibar.text(), "");

        open(&mut app);
        app.update(Action::OmnibarEdit(cambium::TextCommand::Move {
            movement: cambium::CaretMove::GraphemeLeft,
            extend: false,
        }));
        assert_eq!((app.omnibar.text(), app.omnibar.input.caret()), ("https://first.test/", 0));
        assert!(!app.omnibar.input.has_selection());
        app.reflow_omnibar();
        assert!(app.omnibar.suggestions.is_empty(), "moving the caret is not an edit");

        app.update(Action::OmnibarClose);
        app.focus = FocusTarget::Graph(app.default_graph_pane());
        app.update(Action::OmnibarOpen { command: false });
        assert_eq!(app.omnibar.input.selected_text(), "https://first.test/");

        let mut empty = App::test_stub();
        empty.update(Action::OmnibarOpen { command: false });
        assert_eq!(empty.omnibar.text(), "");
        assert_eq!(empty.omnibar.page, None);
    }
}
