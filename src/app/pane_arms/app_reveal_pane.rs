use super::*;

impl App {
    pub(crate) fn reveal_pane(&mut self, pane: PaneId) {
        if let Some(space) = self.space_of(pane)
            && self.ensure_shared_space(space).is_ok()
            && let Some(layout) = self.space_mut(space)
        {
            let _ = layout.activate(pane);
        }
        self.active_pane = Some(pane);
        if matches!(self.pane_content(pane), Some(PaneContent::Roster)) {
            self.focus = crate::surface::FocusTarget::Pane(pane);
        }
        if self.maximized.is_some() {
            self.maximized = Some(pane);
        }
    }

    pub(crate) fn primary_graph_for_navigation(&self, member: Option<Uuid>) -> Option<PaneId> {
        let graph = member
            .and_then(|node| self.graph_runtimes.graph_containing_member(node))
            .or_else(|| self.active_pane.and_then(|pane| self.graph_for_pane(pane)))
            .unwrap_or_else(|| self.graph_runtimes.active_graph());
        self.graph_pane_for_navigation(graph)
    }

    pub(crate) fn graph_pane_for_navigation(&self, graph: GraphId) -> Option<PaneId> {
        let source = self.active_pane.and_then(|pane| self.forme_for_pane(pane));
        let candidates = self
            .frisket
            .iter_leaves()
            .chain(
                self.lenses
                    .iter()
                    .flatten()
                    .flat_map(|space| space.iter_leaves()),
            )
            .filter(|(_, content, id)| matches!(content, PaneContent::Orrery) && *id == graph)
            .map(|(pane, _, _)| pane)
            .collect::<Vec<_>>();
        if let Some(pane) = self.active_pane.filter(|p| candidates.contains(p)) {
            return Some(pane);
        }
        candidates
            .iter()
            .copied()
            .find(|pane| self.forme_for_pane(*pane) == source)
            .or_else(|| candidates.first().copied())
    }

    pub(in super::super) fn focus_workspace_map(&mut self) -> Vec<Effect> {
        let Some(pane) = self.primary_graph_for_navigation(None) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.focus = crate::surface::FocusTarget::Graph(pane);
        self.publish_graph_context(pane);
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(in super::super) fn set_workspace_map(&mut self, map: bool) -> Vec<Effect> {
        let member = if let Some(pane) = self.focused_graph_pane() {
            self.graph_pane_focused_member(pane)
        } else {
            self.browser_command_target().map(|(member, _)| member)
        };
        let Some(pane) = self.primary_graph_for_navigation(member) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.focus = crate::surface::FocusTarget::Graph(pane);
        if map {
            let current = self
                .graph_for_pane(pane)
                .and_then(|graph| self.current_page(graph));
            if let Some(document) = current.or(member) {
                self.graph_pane_select_member(pane, document);
            }
            self.with_graph_pane(pane, |canvas| {
                let view = canvas.viewport();
                if canvas.focused_screen_position().is_some_and(|(x, y)| {
                    x < 24.0
                        || y < 24.0
                        || x > view.view.0 as f32 - 24.0
                        || y > view.view.1 as f32 - 24.0
                }) {
                    canvas.center_on_selected();
                }
            });
            vec![Effect::SaveSession, Effect::Redraw]
        } else if let Some(member) = member {
            self.read_graph_member(member)
        } else {
            vec![Effect::Redraw]
        }
    }

    pub(in super::super) fn read_graph_member(&mut self, member: Uuid) -> Vec<Effect> {
        let Some(graph) = self.graph_runtimes.graph_containing_member(member) else {
            return vec![Effect::Redraw];
        };
        self.read_member_in_graph(graph, member)
    }

    pub(crate) fn read_member_in_graph(&mut self, graph: GraphId, member: Uuid) -> Vec<Effect> {
        self.capture_scope_origin();
        if !self
            .graph_runtimes
            .canvas(graph)
            .is_some_and(|canvas| canvas.graph().get_node_by_id(member).is_some())
        {
            return vec![Effect::Redraw];
        }
        let Some(pane) = self.graph_pane_for_navigation(graph) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.graph_pane_select_member(pane, member);
        self.focus = crate::surface::FocusTarget::Graph(pane);
        self.open_workbench_document(true)
    }

    pub(in super::super) fn activate_workbench_member(&mut self, view: Uuid) -> Vec<Effect> {
        let owner = self.workbench_owner_pane().or_else(|| {
            let member = self.browser_command_target().map(|(member, _)| member);
            self.primary_graph_for_navigation(member)
        });
        let Some(owner) = owner
            .and_then(|pane| self.reader_pane_for(pane))
            .filter(|pane| {
                self.workbench_for_pane(*pane)
                    .is_some_and(|w| w.has_tile(view))
            })
        else {
            return vec![Effect::Redraw];
        };
        let target = self.read_target(owner, view);
        let Some(effects) = self.show_reading_view(target, None) else {
            return vec![Effect::Redraw];
        };
        self.record_scope_reading(owner, self.live_document(target));
        effects
    }

    pub(crate) fn read_visit_in_pane(&mut self, pane: PaneId, member: Uuid) -> Vec<Effect> {
        let target = self.read_target_for_document(pane, member);
        self.show_reading_view(target, None)
            .unwrap_or_else(|| vec![Effect::Redraw])
    }

    pub(crate) fn reveal_reading_on_graph(
        &mut self,
        target: crate::reading_view::ReadTarget,
    ) -> Vec<Effect> {
        let Some(graph) = self.graph_for_pane(target.pane) else {
            return vec![Effect::Redraw];
        };
        let Some(pane) = self.graph_pane_for_navigation(graph) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.graph_pane_select_member(pane, self.live_document(target));
        self.with_graph_pane(pane, |canvas| canvas.center_on_selected());
        self.focus = crate::surface::FocusTarget::Graph(pane);
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(crate) fn reveal_relationship(
        &mut self,
        target: crate::relationship_navigation::RelationshipTarget,
    ) -> Vec<Effect> {
        if !self.valid_relationship(target.clone()) {
            return vec![Effect::Redraw];
        }
        let Some(pane) = self.graph_pane_for_navigation(target.graph) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.graph_pane_select_member(pane, target.member);
        self.with_graph_pane(pane, |canvas| canvas.center_on_selected());
        self.focus = crate::surface::FocusTarget::Graph(pane);
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(in super::super) fn reveal_graph_member(&mut self, member: Uuid) -> Vec<Effect> {
        if self
            .graph_runtimes
            .graph_containing_member(member)
            .is_none()
        {
            return vec![Effect::Redraw];
        }
        let Some(pane) = self.primary_graph_for_navigation(Some(member)) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.graph_pane_select_member(pane, member);
        self.with_graph_pane(pane, |canvas| canvas.center_on_selected());
        self.focus = crate::surface::FocusTarget::Graph(pane);
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(in super::super) fn toggle_tool_pane(&mut self, kind: PaneKindId) -> Vec<Effect> {
        if matches!(kind.as_str(), kind::GRAPH | kind::WORKBENCH) {
            return vec![Effect::Redraw];
        }
        let existing = self.frisket.pane_for_kind(kind.as_str());
        let map = self.map_navigation_active();
        let main = self
            .frisket
            .iter_leaves()
            .find_map(|(pane, content, _)| {
                (if map {
                    matches!(content, PaneContent::Orrery)
                } else {
                    matches!(content, PaneContent::Workbench)
                })
                .then_some(pane)
            })
            .unwrap_or_else(|| self.default_graph_pane());
        let visible = existing.is_some_and(|pane| self.frisket.showing(pane));
        let focused = self.active_pane.filter(|id| {
            kind.as_str() == kind::COMMS
                && Some(*id) != existing
                && self.space_of(*id) == Some(SpaceRef::Primary)
        });
        let Some(pane) = existing else {
            if focused.is_none() {
                self.reveal_pane(main);
            }
            return self.summon_pane(kind);
        };
        let beside = focused.unwrap_or(main);
        if self.frisket.toggle_existing(pane, main, beside).is_err() {
            return vec![Effect::Redraw];
        }
        self.reveal_pane(if visible { main } else { pane });
        if visible && self.focus == crate::surface::FocusTarget::Pane(pane) {
            self.focus = if matches!(self.pane_content(main), Some(PaneContent::Orrery)) {
                crate::surface::FocusTarget::Graph(main)
            } else {
                crate::surface::FocusTarget::Pane(main)
            };
        }
        self.index_pane_spaces();
        vec![Effect::SaveSession, Effect::Redraw]
    }

    pub(in super::super) fn summon_pane(&mut self, kind: PaneKindId) -> Vec<Effect> {
        if kind.as_str() == crate::panes::kind::SETTINGS {
            if let Some(mods) = &self.mods {
                mods.refresh_changes();
            }
        }
        let Some(definition) = crate::panes::pane_definition(kind.as_str()) else {
            self.events.push(AppEvent::InteractionMissed {
                what: "summon-pane",
                target: kind.0,
            });
            return vec![Effect::Redraw];
        };
        if let Some(source) = definition.default_source.clone() {
            return self.open_contributed_pane(kind, source);
        }
        let Some(content) = crate::panes::legacy_pane_content(&kind) else {
            self.events.push(AppEvent::InteractionMissed {
                what: "summon-pane",
                target: definition.display_name.to_string(),
            });
            return vec![Effect::Redraw];
        };
        let id = PaneId(self.next_pane_id);
        let (space, anchor) = match self
            .active_pane
            .and_then(|a| self.space_of(a).map(|s| (s, a)))
        {
            Some((s, a)) => (s, Some(a)),
            None => (
                SpaceRef::Primary,
                self.frisket
                    .iter_leaves()
                    .find(|(_, c, _)| matches!(c, PaneContent::Orrery))
                    .map(|(id, _, _)| id),
            ),
        };
        if let Err(reason) = self.ensure_shared_space(space) {
            self.events.push(AppEvent::InteractionMissed {
                what: "summon-pane",
                target: reason,
            });
            return vec![Effect::Redraw];
        }
        let existing = (definition.multiplicity != PaneMultiplicity::Many)
            .then(|| {
                self.space(space)?
                    .iter_leaves()
                    .find_map(|(id, existing, _)| {
                        (existing.kind_id().as_str() == kind.as_str()).then_some(id)
                    })
            })
            .flatten();
        if let Some(existing) = existing {
            self.reveal_pane(existing);
            return vec![Effect::Redraw];
        }
        let graph_id = content
            .follows_active_graph()
            .then(|| {
                anchor
                    .and_then(|pane| self.graph_for_pane(pane))
                    .or_else(|| {
                        self.focused_graph_pane()
                            .and_then(|pane| self.graph_for_pane(pane))
                    })
                    .unwrap_or_else(|| self.graph_runtimes.active_graph())
            })
            .unwrap_or_else(GraphId::nil);
        let Some(layout) = self.space_mut(space) else {
            return vec![Effect::Redraw];
        };
        let placed = layout.place_tool(anchor, id, content, graph_id);
        if placed {
            self.next_pane_id += 1;
            self.reveal_pane(id);
            self.index_pane_spaces();
            self.events
                .push(AppEvent::PaneSummoned(definition.display_name.to_string()));
            vec![Effect::SaveSession, Effect::Redraw]
        } else {
            vec![Effect::Redraw]
        }
    }

    pub(in super::super) fn move_pane_section(
        &mut self,
        pane: PaneId,
        section: String,
        delta: i32,
    ) -> Vec<Effect> {
        let Some(space) = self.space_of(pane) else {
            return vec![Effect::Redraw];
        };
        let Some(layout) = self.space_mut(space) else {
            return vec![Effect::Redraw];
        };
        let mut moved = false;
        if let Some(cfg) = layout.content_mut(pane).and_then(|c| c.composition_mut())
            && let Some(from) = cfg.sections.iter().position(|s| s == &section)
        {
            let to = (from as i32 + delta).clamp(0, cfg.sections.len() as i32 - 1) as usize;
            if to != from {
                let id = cfg.sections.remove(from);
                cfg.sections.insert(to, id);
                moved = true;
            }
        }
        if moved {
            self.events.push(AppEvent::PaneSectionMoved(section));
            vec![Effect::SaveSession, Effect::Redraw]
        } else {
            vec![Effect::Redraw]
        }
    }
}
