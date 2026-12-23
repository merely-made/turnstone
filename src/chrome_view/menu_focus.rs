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
            self.menu_opener = self.runner.focus(self.projections[0]);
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
            if let Some(opener) = self.menu_opener.take() {
                self.runner.set_focus(projection, Some(opener));
            }
            return Some(Vec::new());
        }
        if !matches!(key, "up" | "down" | "left" | "right" | "enter") {
            return None;
        }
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
            self.settle_menu();
        } else {
            let next = if matches!(key, "up" | "left") {
                (at + targets.len() - 1) % targets.len()
            } else {
                (at + 1) % targets.len()
            };
            let row = targets[next].0;
            self.runner.update(|state| state.menu_selected = row);
        }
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
