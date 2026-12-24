use super::*;
use genet_scripted_dom::NodeId;

impl ChromeSurfaces {
    fn menu_node(&self) -> Option<NodeId> {
        self.runner.state().menu?;
        let root = self.runner.window_root(self.projections[0])?;
        self.dom
            .borrow()
            .all_with_class(root, "chrome-menu")
            .into_iter()
            .next()
    }

    fn menu_targets(&self) -> Vec<(usize, NodeId)> {
        let Some(menu) = self.menu_node() else {
            return Vec::new();
        };
        let dom = self.dom.borrow();
        let namespace = layout_dom_api::Namespace::from("");
        let disabled = layout_dom_api::LocalName::from("aria-disabled");
        dom.all_with_class(menu, "chrome-menu-entry")
            .into_iter()
            .enumerate()
            .filter_map(|(row, entry)| {
                dom.all_with_class(entry, "shell-control")
                    .into_iter()
                    .find(|node| dom.attribute(*node, &namespace, &disabled) != Some("true"))
                    .map(|control| (row, control))
            })
            .collect()
    }

    fn menu_column(&self, targets: &[(usize, NodeId)], at: usize) -> Vec<usize> {
        let shown = || {
            let root = self.runner.window_root(self.projections[0])?;
            let dom = self.dom.borrow();
            let place = |row: &(usize, NodeId)| self.layouts[0].placed_rect(&dom, root, row.1);
            let places: Vec<_> = targets.iter().map(place).collect::<Option<_>>()?;
            let middle = places[at].0 + places[at].2 / 2.0;
            let shares = |row: &usize| {
                let (left, _, width, _) = places[*row];
                (left..left + width).contains(&middle)
            };
            Some((0..places.len()).filter(shares).collect())
        };
        shown().unwrap_or_else(|| (0..targets.len()).collect())
    }

    pub(super) fn settle_menu(&mut self) {
        let targets = self.menu_targets();
        let selected = self.runner.state().menu_selected;
        let row = targets
            .iter()
            .find(|(row, _)| *row >= selected)
            .or(targets.last())
            .map(|(row, _)| *row);
        if let Some(row) = row.filter(|row| *row != selected) {
            self.runner.update(|state| state.menu_selected = row);
        }
    }

    pub(super) fn settle_menu_keys(&mut self) {
        self.settle_menu();
        if !self.has_menu() {
            return self.settle_area();
        }
        let selected = self.runner.state().menu_selected;
        let row = self
            .menu_targets()
            .into_iter()
            .find(|(row, _)| *row == selected)
            .map(|(_, control)| control);
        self.give_focus(row);
    }

    fn mark_focused_row(&mut self) {
        let marked = self.runner.state().menu_selected;
        let row = self
            .focused_control()
            .and_then(|focused| self.menu_row_of(focused));
        if let Some(row) = row.filter(|row| *row != marked) {
            self.runner.update(|state| state.menu_selected = row);
        }
    }

    pub(super) fn settle_shown_menu(&mut self) {
        let left = self.area.is_some()
            && self
                .focused_control()
                .is_some_and(|focused| !self.is_in_menu(focused));
        if left {
            self.dismiss_menu();
            return;
        }
        self.mark_focused_row();
        self.settle_menu();
    }

    pub(super) fn is_in_menu(&self, node: NodeId) -> bool {
        self.menu_node().is_some_and(|menu| self.within(menu, node))
    }

    pub(super) fn menu_row_of(&self, node: NodeId) -> Option<usize> {
        let entries = {
            let dom = self.dom.borrow();
            dom.all_with_class(self.menu_node()?, "chrome-menu-entry")
        };
        entries
            .into_iter()
            .position(|entry| self.within(entry, node))
    }

    pub(super) fn menu_offset(&self) -> f32 {
        self.menu_node()
            .map_or(0.0, |menu| self.layouts[0].element_offset(menu))
    }

    pub(super) fn hold_menu(&mut self, offset: f32, reveal: bool) {
        let Some(menu) = self.menu_node() else {
            return;
        };
        let selected = self.runner.state().menu_selected;
        let control = self
            .menu_targets()
            .into_iter()
            .find(|(row, _)| reveal && *row == selected)
            .map(|(_, control)| control);
        self.hold_element(menu, offset, control);
    }

    /// Keeps a scrolling part of the chrome where it was, or moves it just far
    /// enough to show `control`.
    pub(super) fn hold_element(&mut self, owner: NodeId, offset: f32, control: Option<NodeId>) {
        self.absorb_dom_mutations();
        let Some(root) = self.runner.window_root(self.projections[0]) else {
            return;
        };
        let sheet = crate::ui::chrome_sheet(&self.appearance);
        let scale = self.window_scale(0);
        let dom = self.dom.borrow();
        let layout = &mut self.layouts[0];
        layout.set_scale(scale);
        layout.hold_element(&dom, root, &sheet, owner, offset, control);
    }

    pub(super) fn note_menu_opener(&mut self, had_menu: bool) {
        if !had_menu && self.has_menu() {
            self.menu_opener = self.focused_control();
        }
    }

    pub(crate) fn dismiss_menu(&mut self) -> bool {
        if self.runner.state().menu.is_none() {
            return false;
        }
        self.runner.update(|state| state.menu = None);
        true
    }

    pub(crate) fn has_menu(&self) -> bool {
        self.runner.state().menu.is_some()
    }

    pub(crate) fn menu_key(&mut self, key: &str) -> Option<Vec<ChromeIntent>> {
        self.runner.state().menu?;
        let projection = self.projections[0];
        if key == "escape" {
            self.dismiss_menu();
            let opener = self.menu_opener.take();
            if opener.is_some() {
                self.give_focus(opener);
            }
            self.settle_area();
            return Some(Vec::new());
        }
        if !matches!(
            key,
            "up" | "down" | "left" | "right" | "home" | "end" | "enter"
        ) {
            return None;
        }
        self.mark_focused_row();
        self.settle_menu();
        let targets = self.menu_targets();
        if targets.is_empty() {
            return Some(Vec::new());
        }
        let offset = self.menu_offset();
        let selected = self.runner.state().menu_selected;
        let at = targets
            .iter()
            .position(|(row, _)| *row == selected)
            .unwrap_or_default();
        let mut intents = Vec::new();
        if key == "enter" {
            intents = self.runner.dispatch_click(
                projection,
                targets[at].1,
                PointerClick::at((0.0, 0.0)),
            );
            if intents.iter().any(closes_navigation_menu) {
                self.dismiss_menu();
            }
        } else {
            let line = match key {
                "up" | "down" => self.menu_column(&targets, at),
                _ => (0..targets.len()).collect(),
            };
            let place = line.iter().position(|row| *row == at).unwrap_or_default();
            let next = match key {
                "home" => 0,
                "end" => line.len() - 1,
                "up" | "left" => (place + line.len() - 1) % line.len(),
                _ => (place + 1) % line.len(),
            };
            let row = targets[line[next]].0;
            self.runner.update(|state| state.menu_selected = row);
        }
        self.settle_menu_keys();
        self.hold_menu(offset, true);
        Some(intents)
    }
}

pub(super) fn closes_navigation_menu(intent: &ChromeIntent) -> bool {
    !matches!(
        intent,
        ChromeIntent::MenuChanged | ChromeIntent::EditRelationship(_)
    )
}
