use super::*;

enum RetainedAction {
    HistoryMenu(HistoryDirection),
    ActivityMenu(crate::controls::places::Role),
    Member(ChromeIntent),
    Focus,
    Click,
}

impl ChromeSurfaces {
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
            Some(
                ChromeMenu::Panes | ChromeMenu::History(_)
                    | ChromeMenu::Connections
                    | ChromeMenu::ConnectionReport
                    | ChromeMenu::Activity(..)
            )
        );
        let focus = self
            .runner
            .focus(projection)
            .filter(|node| self.has_keys_at(*node));
        let published = self.published_controls(root, menu_open);
        let sheet = crate::ui::chrome_sheet(&self.appearance);
        let scale = self.window_scale(0);
        let dom = self.dom.borrow();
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
                let in_menu = *published.get(&source)?;
                if !matches!(
                    node.role(),
                    accesskit::Role::Button | accesskit::Role::RadioButton
                ) || node.bounds().is_none()
                {
                    return None;
                }
                if in_menu && self.runner.state().menu == Some(ChromeMenu::ConnectionReport) {
                    let summary = self
                        .runner
                        .state()
                        .connection_report
                        .iter()
                        .map(|(key, value)| format!("{key}: {value}"))
                        .collect::<Vec<_>>()
                        .join(". ");
                    node.set_description(summary);
                }
                node.set_children(Vec::new());
                if !node.is_disabled() {
                    node.add_action(accesskit::Action::Focus);
                    if self.routes_accessibility_action(source, accesskit::Action::ShowContextMenu)
                    {
                        node.add_action(accesskit::Action::ShowContextMenu);
                    }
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

    fn published_controls(
        &self,
        root: genet_scripted_dom::NodeId,
        menu_open: bool,
    ) -> std::collections::HashMap<genet_scripted_dom::NodeId, bool> {
        let dom = self.dom.borrow();
        let mut published = std::collections::HashMap::new();
        let areas = ChromeArea::ALL.into_iter().flat_map(ChromeArea::classes);
        for class in areas.chain([&connection_card::DECK, &"history-workspace-overlay"]) {
            let mut pending = dom.all_with_class(root, class);
            while let Some(node) = pending.pop() {
                published.insert(node, false);
                pending.extend(dom.dom_children(node));
            }
        }
        if menu_open {
            for menu in dom.all_with_class(root, "chrome-menu") {
                let controls = dom.all_with_class(menu, "shell-control");
                published.extend(controls.into_iter().map(|node| (node, true)));
            }
        }
        published
    }

    pub(crate) fn routes_accessibility_action(
        &self,
        node: genet_scripted_dom::NodeId,
        action: accesskit::Action,
    ) -> bool {
        self.retained_action(node, action).is_some()
    }

    // Lint and dispatch must agree on the handler. Dispatch also requires
    // an enabled control advertising this action at the captured generation.
    fn retained_action(
        &self,
        node: genet_scripted_dom::NodeId,
        action: accesskit::Action,
    ) -> Option<RetainedAction> {
        use accesskit::Action;
        match action {
            Action::ShowContextMenu => self
                .history_direction(node)
                .map(RetainedAction::HistoryMenu)
                .or_else(||self.member_context(node).map(RetainedAction::Member))
                .or_else(|| self.activity_control(node).map(RetainedAction::ActivityMenu)),
            Action::Focus => Some(RetainedAction::Focus),
            Action::Click | Action::Expand | Action::Collapse => Some(RetainedAction::Click),
            _ => None,
        }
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
        match self.retained_action(node, action)? {
            RetainedAction::HistoryMenu(direction) => {
                self.focus_for_reader(node);
                let intent=self.history_secondary(direction).map(ChromeIntent::Named).unwrap_or(ChromeIntent::MenuChanged);
                Some(vec![intent])
            },
            RetainedAction::Member(intent)=>{self.focus_for_reader(node);Some(vec![intent])},
            RetainedAction::ActivityMenu(role) => {
                self.focus_for_reader(node);
                self.activity_menu(role, None);
                Some(vec![ChromeIntent::MenuChanged])
            },
            RetainedAction::Focus => {
                self.focus_for_reader(node);
                Some(Vec::new())
            },
            RetainedAction::Click => {
                let had_menu = self.has_menu();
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
                self.note_menu_opener(had_menu);
                self.settle_menu_keys();
                Some(intents)
            },
        }
    }
}
