use std::sync::Arc;

use fetch::{Network, WireError};
use uuid::Uuid;

use super::*;
use crate::content::{NodeContent, Refusal, Unreached};
use crate::network::{Command, is_out_of_reach};

const LISTED: &str = "Turnstone did not open this page. It is on a list of dangerous sites.";
const ANYWAY: &str =
    "Opened anyway, pages of this host are not stopped again until Turnstone closes.";
const OFFLINE: &str = "Offline mode is on, and this page is not kept on this computer.";
const HELD_OFFLINE: &str = "Turnstone was started without the network, by TURNSTONE_OFFLINE.";
const LEFT_OFFLINE: &str = "Offline mode is on. ";
const UNPROVEN: &str = "The page may come from someone who poses as this site.";

type Way = (&'static str, Action);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NotShown {
    pub(crate) name: &'static str,
    pub(crate) heading: &'static str,
    pub(crate) facts: Vec<String>,
    pub(crate) ways: Vec<Way>,
    pub(crate) note: Option<&'static str>,
    pub(crate) dangerous: bool,
}

impl NotShown {
    fn not_loaded(facts: Vec<String>, ways: impl IntoIterator<Item = Way>) -> Self {
        Self {
            name: "Page not loaded",
            heading: "This page could not be loaded.",
            facts,
            ways: ways.into_iter().collect(),
            note: None,
            dangerous: false,
        }
    }
}

impl App {
    pub(crate) fn follow_network(&mut self, network: Arc<Network>) {
        self.network = network;
    }

    pub(crate) fn network_changed(&mut self) -> Vec<Effect> {
        let mut effects = vec![Effect::Redraw];
        if self.network.is_offline() {
            return effects;
        }
        let notice = &mut self.reading.workbench_notice;
        notice.take_if(|notice| notice.starts_with(LEFT_OFFLINE));
        let states = self.content.states();
        let waiting = states.filter(|(_, state)| {
            matches!(state, NodeContent::Unreached(page) if page.why == WireError::Offline)
        });
        let waiting: Vec<_> = waiting.map(|(node, _)| node).collect();
        effects.extend(waiting.into_iter().flat_map(|node| self.open_again(node)));
        effects
    }

    pub(crate) fn web_view_left_offline(&mut self, node: Uuid, address: &str) {
        self.content.note_surface_settled(node);
        self.refuse_workbench(format!("{LEFT_OFFLINE}{address} was not opened."));
    }

    pub(super) fn is_page_of(&self, node: Uuid, url: &str) -> bool {
        self.graph_runtimes
            .graph_containing_member(node)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| browse::still_current(canvas, node, url))
    }

    pub(super) fn page_unreached(
        &mut self,
        request: fetch::FetchRequestId,
        node: Uuid,
        url: &str,
        page: Unreached,
    ) -> Vec<Effect> {
        let answers = self.content.settle_fetch(node, request) && self.is_page_of(node, url);
        match answers && self.is_awaited(node) && !self.node_uses_web_surface(node) {
            true => self.show_unreached(node, page),
            false => Vec::new(),
        }
    }

    pub(super) fn is_awaited(&self, node: Uuid) -> bool {
        let state = self.content.get(node);
        state.is_some_and(NodeContent::can_open_again) || self.is_beside_map(node)
    }

    fn is_beside_map(&self, node: Uuid) -> bool {
        let pane = self
            .focused_graph_pane()
            .unwrap_or_else(|| self.default_graph_pane());
        self.graph_pane_focused_member(pane) == Some(node) && self.reader_pane_for(pane).is_none()
    }

    pub(crate) fn show_unreached(&mut self, node: Uuid, page: Unreached) -> Vec<Effect> {
        let mut effects = self.open_tile_beside_map(node);
        let state = format!("unreached: {}", page.why);
        self.content.note_unreached(node, page);
        self.events.push(AppEvent::ContentState { node, state });
        effects.extend([Effect::CloseContent { node }, Effect::Redraw]);
        effects
    }

    pub(crate) fn stop_web_view(&mut self, node: Uuid, address: &str) -> Vec<Effect> {
        let refused = self.refuse_listed(node, address);
        if !refused.is_empty() || !is_out_of_reach(&self.network, address) {
            return refused;
        }
        let page = Unreached {
            address: address.to_owned(),
            why: WireError::Offline,
        };
        self.show_unreached(node, page)
    }

    pub(super) fn open_tile_beside_map(&mut self, node: Uuid) -> Vec<Effect> {
        if !self.is_beside_map(node) {
            return Vec::new();
        }
        self.content.note_requested(node);
        self.open_in_workbench()
    }

    pub(crate) fn not_shown(&self, node: Uuid) -> Option<NotShown> {
        let Some(state) = self.content.get(node) else {
            return self.file_page(node, self.can_step_back(node));
        };
        let back = || {
            let back = ("Go back", Action::LeaveNotShown(node));
            self.can_leave(node, state).then_some(back)
        };
        let again = || ("Try again", Action::TryAgain(node));
        Some(match state {
            NodeContent::Refused(refusal) => {
                let list = refusal.list.as_deref().unwrap_or("Not named");
                let anyway = ("Open it anyway", Action::OpenRefused(node));
                NotShown {
                    name: "Page not opened",
                    heading: LISTED,
                    facts: vec![
                        format!("Address: {}", refusal.address),
                        format!("List: {list}"),
                        format!("Rule: {}", refusal.rule),
                    ],
                    ways: back().into_iter().chain([anyway]).collect(),
                    note: Some(ANYWAY),
                    dangerous: true,
                }
            },
            NodeContent::Failed(why) => {
                let reason = (!why.is_empty()).then(|| format!("Reason: {why}"));
                let ways = [Some(again()), back()];
                NotShown::not_loaded(reason.into_iter().collect(), ways.into_iter().flatten())
            },
            NodeContent::Unreached(page) => {
                let address = format!("Address: {}", page.address);
                let held = crate::offline::enabled();
                if page.why == WireError::Offline && self.network.is_offline() {
                    let online = Action::Network(Command::Offline(false));
                    let online = (!held).then_some(("Go online", online));
                    let ways = [online, back()].into_iter().flatten();
                    return Some(NotShown {
                        heading: OFFLINE,
                        note: held.then_some(HELD_OFFLINE),
                        ..NotShown::not_loaded(vec![address], ways)
                    });
                }
                let chosen = matches!(
                    page.why,
                    WireError::Proxy(..) | WireError::ProxyScript(_) | WireError::NamesSilent(_)
                );
                let settings = ("Network settings", Action::Network(Command::Show));
                let ways = [Some(again()), chosen.then_some(settings), back()];
                let facts = vec![address, format!("Reason: {}", page.why)];
                let unproven = matches!(page.why, WireError::Untrusted(_));
                NotShown {
                    note: unproven.then_some(UNPROVEN),
                    dangerous: unproven,
                    ..NotShown::not_loaded(facts, ways.into_iter().flatten())
                }
            },
            _ => return None,
        })
    }

    fn can_leave(&self, node: Uuid, state: &NodeContent) -> bool {
        link_was_followed(state) || self.can_step_back(node)
    }

    fn can_step_back(&self, node: Uuid) -> bool {
        self.live_can_step(node, true) == Some(true)
            || self.member_can_back(node)
            || self.scope_controls().back.is_some()
    }

    pub(super) fn leave_not_shown(&mut self, node: Uuid) -> Vec<Effect> {
        match self.content.get(node) {
            Some(state) if link_was_followed(state) => return self.open_again(node),
            Some(state) if !state.did_not_open() => return Vec::new(),
            None if !self.is_file(node) => return Vec::new(),
            _ => {},
        }
        if let Some(mut effects) = self.step_closed_page(node, true) {
            effects.extend(self.open_again(node));
            return effects;
        }
        match self.member_can_back(node) {
            true => self.step_page(node, true),
            false => self.history_command(false),
        }
    }

    pub(super) fn try_again(&mut self, node: Uuid) -> Vec<Effect> {
        let state = self.content.get(node);
        match state.is_some_and(NodeContent::did_not_open) {
            true => self.open_again(node),
            false => Vec::new(),
        }
    }

    pub(super) fn open_again(&mut self, node: Uuid) -> Vec<Effect> {
        if self.content.live_views.contains_key(&node) {
            self.content.note_closed(node);
            return vec![Effect::Redraw];
        }
        let Some(address) = self.content_address(node).map(str::to_owned) else {
            return Vec::new();
        };
        let mut effects = self.respawn_content(node, address);
        effects.push(Effect::Redraw);
        effects
    }
}

fn link_was_followed(state: &NodeContent) -> bool {
    matches!(state, NodeContent::Refused(Refusal { link_followed, .. }) if *link_followed)
}

#[cfg(test)]
#[path = "not_shown/tests.rs"]
mod tests;
