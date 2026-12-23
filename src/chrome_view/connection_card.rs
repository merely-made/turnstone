use super::*;
use crate::connection_answer::Command;
use genet_scripted_dom::NodeId;
use graphshell_host::connection_answer::{ConnectionCommand, ConnectionPanel, connection_panel};

const DECK: &str = "chrome-focus-cards";
/// Below this the card leaves out how many links each route has.
const NARROW: f32 = 300.0;

/// The connection question as the chrome shows it.
#[derive(Default)]
pub(super) struct Shown {
    asked: u64,
    pub(super) panel: Option<ConnectionPanel>,
    radio: cambium::RadioGroup,
    waiting_for_focus: bool,
    take_focus: bool,
}

impl Shown {
    pub(super) fn sync(&mut self, now: Option<(u64, ConnectionPanel)>) {
        let asked = now.as_ref().map_or(self.asked, |(asked, _)| *asked);
        self.waiting_for_focus = now.is_some() && (self.waiting_for_focus || asked != self.asked);
        self.asked = asked;
        self.panel = now.map(|(_, panel)| panel);
        self.radio.label = "Routes".into();
        if let Some(ConnectionPanel::Answered(card)) = &self.panel {
            self.radio.selected = card.chosen;
        }
    }

    /// Hands the focus over in the first build that draws the card.
    pub(super) fn settle_focus(&mut self, visible: bool) {
        self.take_focus = self.waiting_for_focus && visible;
        self.waiting_for_focus &= !visible;
        self.radio.focus_request =
            (self.take_focus && self.has_routes()).then_some(self.radio.selected);
    }

    fn has_routes(&self) -> bool {
        matches!(&self.panel, Some(ConnectionPanel::Answered(card)) if !card.routes.is_empty())
    }

    pub(super) fn view(&self, width: f32) -> Option<ChromeView> {
        Some(connection_panel(
            self.panel.as_ref()?,
            width < NARROW,
            self.take_focus && !self.has_routes(),
            |state: &mut ChromeState| &mut state.connection.radio,
            |_: &mut ChromeState, command| ChromeIntent::Connection(Command::Card(command)),
        ))
    }
}

pub(super) fn question(source: crate::relationship_navigation::RelationshipSource) -> ChromeIntent {
    ChromeIntent::Connection(Command::Choose {
        graph: source.graph,
        from: source.member,
    })
}

impl ChromeSurfaces {
    /// Follows the question being asked and let go. The control that had the
    /// focus before gets it back.
    pub(super) fn settle_connection(&mut self, was_open: bool) {
        let shown = &self.runner.state().connection;
        let (open, took_focus) = (shown.panel.is_some(), shown.take_focus);
        if took_focus {
            self.connection_keys = true;
            self.connection_ring = true;
        }
        if was_open && !open {
            self.connection_keys = false;
            let opener = self.menu_opener.take();
            self.runner.set_focus(self.projections[0], opener);
        }
    }

    pub(crate) fn connection_has_keys(&self) -> bool {
        self.connection_keys
            && self.runner.state().connection.panel.is_some()
            && self.focus_cards_visible()
    }

    fn deck(&self) -> Option<NodeId> {
        let root = self.runner.window_root(self.projections[0])?;
        let dom = self.dom.borrow();
        dom.all_with_class(root, DECK).into_iter().next()
    }

    fn within(&self, owner: NodeId, node: NodeId) -> bool {
        let dom = self.dom.borrow();
        std::iter::successors(Some(node), |node| dom.parent(*node)).any(|node| node == owner)
    }

    /// The control in the card that the keys go to, once it should be shown.
    pub(super) fn connection_ring(&self) -> Option<NodeId> {
        let focus = self.runner.focus(self.projections[0])?;
        let shown = self.connection_ring && self.connection_has_keys();
        (shown && self.within(self.deck()?, focus)).then_some(focus)
    }

    pub(super) fn give_connection_keys(&mut self, pressed: Option<NodeId>) {
        self.connection_ring = false;
        self.connection_keys = self.runner.state().connection.panel.is_some()
            && self
                .deck()
                .zip(pressed)
                .is_some_and(|(deck, node)| self.within(deck, node));
    }

    fn connection_entry(&self, deck: NodeId) -> Option<NodeId> {
        let dom = self.dom.borrow();
        let chosen = dom.all_with_class(deck, "radio").into_iter().find(|node| {
            let space = layout_dom_api::Namespace::from("");
            let checked = layout_dom_api::LocalName::from("aria-checked");
            dom.attribute(*node, &space, &checked) == Some("true")
        });
        chosen.or_else(|| dom.all_with_class(deck, "shell-control").first().copied())
    }

    pub(crate) fn connection_key(&mut self, event: cambium::KeyEvent) -> Vec<ChromeIntent> {
        self.connection_ring = true;
        let projection = self.projections[0];
        let Some(deck) = self.deck() else {
            return Vec::new();
        };
        let tab = matches!(event.key, cambium::Key::Named(cambium::NamedKey::Tab));
        let held = self.runner.focus(projection);
        let entered = held.is_some_and(|node| self.within(deck, node));
        if !entered {
            let entry = self.connection_entry(deck);
            self.runner.set_focus(projection, entry);
        }
        let mut intents = Vec::new();
        if entered || !tab {
            intents = self.runner.dispatch_key(projection, event);
            intents.retain(|intent| !matches!(intent, ChromeIntent::MenuChanged));
            let now = self.runner.focus(projection);
            if !now.is_some_and(|node| self.within(deck, node)) {
                let entry = self.connection_entry(deck);
                self.runner.set_focus(projection, entry);
            }
        }
        let focus = self.runner.focus(projection);
        self.hold_element(deck, self.layouts[0].element_offset(deck), focus);
        intents
    }
}
