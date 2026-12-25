use super::*;
use cambium::{Key, KeyEvent, NamedKey};
use genet_scripted_dom::NodeId;
use layout_dom_api::{LocalName, Namespace};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChromeArea {
    Toolbar,
    Rail,
    Tiles,
}

impl ChromeArea {
    pub(crate) const ALL: [Self; 3] = [Self::Toolbar, Self::Rail, Self::Tiles];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Toolbar => "toolbar",
            Self::Rail => "rail",
            Self::Tiles => "tiles",
        }
    }

    pub(super) fn classes(self) -> &'static [&'static str] {
        match self {
            Self::Toolbar => &["browser-strip", "mere-title-button"],
            Self::Rail => &["cambium-activity-rail"],
            Self::Tiles => &["cambium-shell-documents"],
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum AreaKey {
    Moved,
    Left,
    Pressed(Vec<ChromeIntent>),
}

impl ChromeSurfaces {
    fn parts(&self, classes: &[&str]) -> Vec<NodeId> {
        let Some(root) = self.runner.window_root(self.projections[0]) else {
            return Vec::new();
        };
        let dom = self.dom.borrow();
        classes
            .iter()
            .flat_map(|class| dom.all_with_class(root, class))
            .collect()
    }

    pub(super) fn control_says(&self, node: NodeId, name: &str, value: &str) -> bool {
        let dom = self.dom.borrow();
        dom.attribute(node, &Namespace::from(""), &LocalName::from(name)) == Some(value)
    }

    pub(super) fn focused_control(&self) -> Option<NodeId> {
        self.runner.focus(self.projections[0])
    }

    pub(super) fn give_focus(&mut self, control: Option<NodeId>) {
        self.runner.set_focus(self.projections[0], control);
    }

    fn area_controls(&self, area: ChromeArea) -> Vec<NodeId> {
        let held = self.focused_control();
        let mut stops: std::collections::HashSet<_> = self
            .runner
            .focusables(self.projections[0])
            .into_iter()
            .collect();
        stops.extend(held);
        let mut pending = self.parts(area.classes());
        pending.reverse();
        let dom = self.dom.borrow();
        let mut controls = Vec::new();
        while let Some(node) = pending.pop() {
            if stops.contains(&node) {
                controls.push(node);
            }
            let children: Vec<_> = dom.dom_children(node).collect();
            pending.extend(children.into_iter().rev());
        }
        controls
    }

    pub(super) fn area_of(&self, node: NodeId) -> Option<ChromeArea> {
        ChromeArea::ALL.into_iter().find(|area| {
            let parts = self.parts(area.classes());
            parts.into_iter().any(|part| self.within(part, node))
        })
    }

    fn area_entry(&self, area: ChromeArea) -> Option<NodeId> {
        let controls = self.area_controls(area);
        let active = controls
            .iter()
            .copied()
            .find(|node| self.control_says(*node, "aria-pressed", "true"));
        active
            .filter(|_| area == ChromeArea::Tiles)
            .or(controls.first().copied())
    }

    pub(crate) fn enter_area(&mut self, area: ChromeArea, control: Option<NodeId>) -> bool {
        self.dismiss_menu();
        let control = control.filter(|control| self.area_of(*control) == Some(area));
        let Some(entry) = control.or_else(|| self.area_entry(area)) else {
            return false;
        };
        self.area = Some(area);
        self.hold_area(Some(entry));
        true
    }

    pub(crate) fn leave_area(&mut self) {
        if self.area.take().is_some() {
            self.give_focus(None);
        }
    }

    pub(crate) fn area(&self) -> Option<ChromeArea> {
        self.area
    }

    fn hold_area(&mut self, control: Option<NodeId>) {
        self.give_focus(control);
        let Some((control, area)) = control.zip(self.area) else {
            return;
        };
        let controls = self.area_controls(area);
        self.area_at = controls
            .iter()
            .position(|held| *held == control)
            .unwrap_or_default();
        let parts = self.parts(area.classes());
        let scroller = parts.into_iter().find(|part| self.within(*part, control));
        if let Some(scroller) = scroller {
            let offset = self.layouts[0].element_offset(scroller);
            self.hold_element(scroller, offset, Some(control));
        }
    }

    pub(super) fn settle_area(&mut self) {
        let Some(area) = self.area else {
            return;
        };
        if self.has_menu() || self.focused_control().is_some() {
            return;
        }
        let controls = self.area_controls(area);
        let opener = self.menu_opener.take();
        let neighbour = controls.get(self.area_at).or(controls.last()).copied();
        self.hold_area(opener.filter(|node| controls.contains(node)).or(neighbour));
    }

    pub(super) fn area_ring(&self) -> Option<NodeId> {
        if self.area.is_none() {
            return self.connection_ring();
        }
        let state = self.runner.state();
        let elsewhere =
            state.menu.is_some() || state.open || state.find.open || state.decision.is_some();
        self.focused_control().filter(|_| !elsewhere)
    }

    pub(crate) fn area_control_name(&self) -> Option<String> {
        self.area?;
        let dom = self.dom.borrow();
        dom.attribute(
            self.focused_control()?,
            &Namespace::from(""),
            &LocalName::from("aria-label"),
        )
        .map(str::to_owned)
    }

    pub(super) fn has_keys_at(&self, node: NodeId) -> bool {
        self.area.is_some()
            || self.connection_has_keys()
            || self
                .parts(&["chrome-menu", connection_card::DECK])
                .into_iter()
                .any(|part| self.within(part, node))
    }

    pub(super) fn focus_for_reader(&mut self, node: NodeId) {
        if self.is_in_menu(node) {
            self.give_focus(Some(node));
        } else if let Some(area) = self.area_of(node) {
            self.area = Some(area);
            self.hold_area(Some(node));
        } else {
            self.area = None;
            self.give_connection_keys(Some(node));
            self.connection_ring = true;
            self.give_focus(Some(node));
        }
    }

    pub(crate) fn area_key(&mut self, event: KeyEvent) -> AreaKey {
        let Some(area) = self.area else {
            return AreaKey::Left;
        };
        if self.dismiss_menu() {
            let opener = self.menu_opener.take();
            self.give_focus(opener);
        }
        let controls = self.area_controls(area);
        let held = self
            .focused_control()
            .and_then(|held| controls.iter().position(|control| *control == held));
        let opens = |surfaces: &Self| {
            held.is_some_and(|at| surfaces.control_says(controls[at], "aria-expanded", "false"))
        };
        let forward = match &event.key {
            _ if controls.is_empty() => return AreaKey::Left,
            Key::Named(NamedKey::Escape) => return AreaKey::Left,
            Key::Named(NamedKey::Enter | NamedKey::Space) if held.is_some() => {
                return AreaKey::Pressed(self.press_held(event));
            },
            Key::Named(NamedKey::ArrowDown) if opens(self) => {
                let press = KeyEvent::new(Key::Named(NamedKey::Enter));
                return AreaKey::Pressed(self.press_held(press));
            },
            Key::Named(NamedKey::Tab) => !event.mods.shift,
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => true,
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => false,
            Key::Named(NamedKey::Home) => {
                self.hold_area(controls.first().copied());
                return AreaKey::Moved;
            },
            Key::Named(NamedKey::End) => {
                self.hold_area(controls.last().copied());
                return AreaKey::Moved;
            },
            _ => return AreaKey::Moved,
        };
        let count = controls.len();
        let next = match held {
            Some(at) if forward => (at + 1) % count,
            Some(at) => (at + count - 1) % count,
            None if forward => 0,
            None => count - 1,
        };
        self.hold_area(Some(controls[next]));
        AreaKey::Moved
    }

    fn press_held(&mut self, event: KeyEvent) -> Vec<ChromeIntent> {
        let had_menu = self.has_menu();
        let intents = self.runner.dispatch_key(self.projections[0], event);
        self.note_menu_opener(had_menu);
        self.settle_menu_keys();
        intents
    }
}
