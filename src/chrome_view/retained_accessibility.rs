// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl ChromeSurfaces {
    /// Menu controls are projected from the retained DOM and current painted layout.
    pub(crate) fn accessibility_controls(
        &mut self,
        w: u32,
        h: u32,
    ) -> Vec<(
        accesskit::NodeId,
        accesskit::Node,
        genet_scripted_dom::NodeId,
        u64,
        bool,
    )> {
        self.absorb_dom_mutations();
        let Some(&projection) = self.projections.first() else {
            return Vec::new();
        };
        let Some(root) = self.runner.window_root(projection) else {
            return Vec::new();
        };
        let menu_open = matches!(
            self.runner.state().menu,
            Some(ChromeMenu::Panes | ChromeMenu::Connections | ChromeMenu::ConnectionReport)
        );
        let focus = self.runner.focus(projection);
        let sheet = crate::ui::chrome_sheet(&self.appearance);
        let scale = self.window_scale(0);
        let dom = self.dom.borrow();
        let toolbar_nodes: std::collections::HashSet<_> = ["toolbar-command", "address-pill", "mere-title-button"]
            .iter().flat_map(|class| dom.all_with_class(root, class)).collect();
        let menu_nodes: std::collections::HashSet<_> = if menu_open {
            dom.all_with_class(root, "chrome-menu")
                .into_iter()
                .flat_map(|menu| dom.all_with_class(menu, "shell-control"))
                .collect()
        } else {
            Default::default()
        };
        let layout = &mut self.layouts[0];
        layout.set_scale(scale);
        let Some((nodes, map, generation)) =
            layout.visible_accessibility_nodes(&dom, root, &sheet, w, h, focus)
        else {
            return Vec::new();
        };
        nodes
            .into_iter()
            .filter_map(|(id, mut node)| {
                let source = *map.get(&id)?;
                let toolbar = toolbar_nodes.contains(&source);
                if !(toolbar || menu_nodes.contains(&source))
                    || node.role() != accesskit::Role::Button
                    || node.bounds().is_none()
                {
                    return None;
                }
                // The retained controls projection omits static popup text.
                if !toolbar && self.runner.state().menu == Some(ChromeMenu::ConnectionReport) {
                    let summary = self.runner.state().connection_report.iter()
                        .map(|(key, value)| format!("{key}: {value}"))
                        .collect::<Vec<_>>().join(". ");
                    node.set_description(summary);
                }
                node.set_children(Vec::new());
                if !node.is_disabled() {
                    node.add_action(accesskit::Action::Focus);
                    if let Some(expanded) = node.is_expanded() {
                        node.add_action(if expanded {
                            accesskit::Action::Collapse
                        } else {
                            accesskit::Action::Expand
                        });
                    }
                }
                let id = uxtree::node_id_for_path(&format!("turnstone/retained-chrome/{}", id.0));
                Some((id, node, source, generation, focus == Some(source)))
            })
            .collect()
    }

    pub(crate) fn accessibility_action(
        &mut self,
        node: genet_scripted_dom::NodeId,
        generation: u64,
        action: accesskit::Action,
        w: u32,
        h: u32,
    ) -> Option<Vec<ChromeIntent>> {
        if !self
            .accessibility_controls(w, h)
            .iter()
            .any(|(_, projected, current, revision, _)| {
                *current == node
                    && *revision == generation
                    && !projected.is_disabled()
                    && projected.supports_action(action)
            })
        {
            return None;
        }
        let projection = *self.projections.first()?;
        match action {
            accesskit::Action::Focus => {
                self.runner.set_focus(projection, Some(node));
                Some(Vec::new())
            },
            accesskit::Action::Click | accesskit::Action::Expand | accesskit::Action::Collapse => {
                let intents =
                    self.runner
                        .dispatch_click(projection, node, PointerClick::at((0.0, 0.0)));
                if intents.iter().any(|intent| {
                    !matches!(
                        intent,
                        ChromeIntent::MenuChanged | ChromeIntent::EditRelationship(_)
                    )
                }) {
                    self.dismiss_menu();
                }
                Some(intents)
            },
            _ => None,
        }
    }
}
