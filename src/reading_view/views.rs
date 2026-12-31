use super::*;
use crate::{observe::AppEvent, panes::PaneContent, surface::FocusTarget};

impl App {
    pub(crate) fn read_target(&self, pane: PaneId, view: Uuid) -> ReadTarget {
        let member = self
            .workbench_for_pane(pane)
            .map_or(view, |w| w.document_for_view(view));
        ReadTarget {
            pane,
            member,
            view: (view != member).then_some(view),
            detached: false,
        }
    }

    pub(crate) fn read_target_for_document(&self, pane: PaneId, member: Uuid) -> ReadTarget {
        self.target_showing(pane, member, true)
    }

    pub(crate) fn page_target_for_document(&self, pane: PaneId, member: Uuid) -> ReadTarget {
        self.target_showing(pane, member, false)
    }

    fn target_showing(&self, pane: PaneId, member: Uuid, sources: bool) -> ReadTarget {
        let Some(w) = self.workbench_for_pane(pane) else {
            return ReadTarget::primary(pane, member);
        };
        let shows = |target: &ReadTarget| {
            self.live_document(*target) == member && (sources || !self.is_source(*target))
        };
        self.reading
            .active
            .get(&pane)
            .filter(|target| {
                shows(target)
                    && w.has_tile(target.id())
                    && w.document_for_view(target.id()) == target.member
            })
            .copied()
            .or_else(|| {
                w.slot_views()
                    .flat_map(|slot| slot.members.iter().copied())
                    .map(|view| self.read_target(pane, view))
                    .filter(shows)
                    .min_by_key(|target| self.is_source(*target))
            })
            .unwrap_or_else(|| ReadTarget::primary(pane, member))
    }

    pub(crate) fn read_target_for_appearance(
        &self,
        pane: PaneId,
        member: Uuid,
        appearance: crate::surface::SurfaceId,
    ) -> Option<ReadTarget> {
        if let Some(target) = self.reading.active.get(&pane).filter(|t| t.detached) {
            return (target.member == member
                && target.appearance(self.pane_window_slot(pane) as u64) == appearance)
                .then_some(*target);
        }
        let workbench = self.workbench_for_pane(pane)?;
        workbench
            .slot_views()
            .flat_map(|slot| slot.members.iter().copied())
            .filter(|&view| workbench.document_for_view(view) == member)
            .map(|view| self.read_target(pane, view))
            .find(|target| target.appearance(self.pane_window_slot(pane) as u64) == appearance)
    }

    pub(crate) fn edit_workbench<R>(
        &mut self,
        pane: PaneId,
        edit: impl FnOnce(&mut platen::Workbench) -> R,
    ) -> Option<R> {
        if let Some(reason) = self.reading.workbench_error.clone() {
            self.refuse_workbench(reason);
            return None;
        }
        let limits = self.project.forme_limits();
        match self.workbench_for_pane_mut(pane)?.try_edit(limits, edit) {
            Ok(value) => {
                self.reading.workbench_notice = None;
                Some(value)
            },
            Err(reason) => {
                self.refuse_workbench(reason);
                None
            },
        }
    }

    pub(crate) fn refuse_workbench(&mut self, reason: String) {
        self.reading.workbench_notice = Some(reason.clone());
        self.note(AppEvent::AffordanceUnavailable {
            what: "workbench",
            target: reason,
        });
    }

    pub(crate) fn current_page(&self, graph: crate::panes::GraphId) -> Option<Uuid> {
        let readers = &self.reading;
        let pane = readers.last_reader.get(&graph).copied().or_else(|| {
            readers
                .scope
                .reader
                .into_iter()
                .chain(readers.active.keys().copied())
                .find(|pane| {
                    readers.active.contains_key(pane) && self.graph_for_pane(*pane) == Some(graph)
                })
        })?;
        let target = *readers.active.get(&pane)?;
        if self.graph_for_pane(pane) != Some(graph) {
            return None;
        }
        match self.pane_content(pane)? {
            PaneContent::Workbench if !target.detached => {
                let layout = self.workbench_for_pane(pane)?;
                if !layout.has_tile(target.id())
                    || layout.document_for_view(target.id()) != target.member
                {
                    return None;
                }
            },
            PaneContent::Tile(member) if target.detached && *member == target.member => {},
            _ => return None,
        }
        let member = self.live_document(target);
        self.graph_runtimes
            .canvas(graph)?
            .graph()
            .get_node_key_by_id(member)?;
        Some(member)
    }

    pub(crate) fn remember_reading(&mut self, target: ReadTarget) {
        let Some(graph) = self.graph_for_pane(target.pane) else {
            return;
        };
        self.reading.last_reader.insert(graph, target.pane);
        let previous = self.reading.active.insert(target.pane, target);
        if !self.reading.trails.contains_key(&target) {
            let mut trail = previous
                .filter(|_| target.view.is_none())
                .and_then(|source| self.reading.trails.get(&source))
                .cloned()
                .unwrap_or_default();
            trail.visit(ReadVisit {
                graph,
                member: target.member,
                view: target.view,
            });
            self.reading.trails.insert(target, trail);
        }
        self.publish_member_context(target.pane, Some(self.live_document(target)));
    }

    pub(crate) fn remember_focused_reading(&mut self) {
        if let Some(target) = self.focused_read_target() {
            self.active_pane = Some(target.pane);
            self.remember_reading(target);
        }
    }

    pub(crate) fn detach_reading(&mut self, source: ReadTarget, pane: PaneId) {
        let target = ReadTarget {
            pane,
            detached: true,
            ..source
        };
        let state = &mut self.reading;
        let preferences = state.preferences(source);
        state.preferences.set(source, Default::default());
        state.preferences.set(target, preferences);
        if let Some(trail) = state.trails.remove(&source) {
            state.trails.insert(target, trail);
        }
        if let Some(anchor) = state.anchors.remove(&source) {
            state.anchors.insert(target, anchor);
        }
        if let Some(progress) = state.progress.remove(&source) {
            state.progress.insert(target, progress);
        }
        state.find.remove(&source);
        if state.active.get(&source.pane) == Some(&source) {
            state.active.remove(&source.pane);
            if let Some(view) = self.active_tile(source.pane) {
                self.remember_reading(self.read_target(source.pane, view));
            } else {
                self.publish_member_context(source.pane, None);
            }
        }
        self.remember_reading(target);
    }

    pub(crate) fn duplicate_view(&mut self) -> Vec<Effect> {
        let source = self.focused_read_target().or_else(|| {
            let pane = self.workbench_owner_pane()?;
            self.active_tile(pane)
                .map(|view| self.read_target(pane, view))
        });
        let Some(source) =
            source.filter(|target| self.pane_content(target.pane) == Some(&PaneContent::Workbench))
        else {
            self.refuse_workbench("Select a reading view to duplicate".into());
            return vec![Effect::Redraw];
        };
        let view = Uuid::new_v4();
        if self.graph_runtimes.graph_containing_member(view).is_some()
            || self.edit_workbench(source.pane, |w| {
                w.document_for_view(source.id()) == source.member
                    && w.duplicate_view_as(source.id(), view)
            }) != Some(true)
        {
            return vec![Effect::Redraw];
        }
        let target = self.read_target(source.pane, view);
        if self.is_source(source) {
            self.keep_source_view(view);
        } else {
            self.retain_surface_start(source, view);
        }
        let preferences = self.reading.preferences(source);
        self.reading.preferences.set(target, preferences);
        if let Some(mut trail) = self.reading.trails.get(&source).cloned()
            && let Some(visit) = trail.current().copied()
        {
            trail.replace_current(ReadVisit {
                view: target.view,
                ..visit
            });
            self.reading.trails.insert(target, trail);
        }
        let anchor = self
            .reading
            .anchors
            .get(&source)
            .or_else(|| {
                self.reading
                    .trails
                    .get(&source)
                    .and_then(|t| t.current_anchor())
            })
            .cloned();
        self.reveal_pane(target.pane);
        self.focus = FocusTarget::Pane(target.pane);
        self.remember_reading(target);
        if let Some(anchor) = anchor {
            if let Some(trail) = self.reading.trails.get_mut(&target) {
                trail.anchor_current(anchor.clone());
            }
            self.reading.anchors.insert(target, anchor);
        }
        self.capture_scope_origin();
        vec![
            Effect::SaveSession,
            Effect::SaveReadingPreferences,
            Effect::Redraw,
        ]
    }

    pub(crate) fn show_reading_view(
        &mut self,
        target: ReadTarget,
        placement: Option<(Uuid, usize)>,
    ) -> Option<Vec<Effect>> {
        let id = target.id();
        let current = self.active_tile(target.pane);
        let shown = self.edit_workbench(target.pane, |w| {
            if w.has_tile(id) {
                if w.document_for_view(id) != target.member {
                    return false;
                }
            } else {
                let peer = placement
                    .map(|p| p.0)
                    .or_else(|| current.filter(|id| w.has_tile(*id)))
                    .or_else(|| {
                        w.slot_views()
                            .find_map(|slot| slot.members.get(slot.active).copied())
                    });
                if !w.open_view_in_slot_of(id, target.member, peer) {
                    return false;
                }
                if let Some((peer, index)) = placement {
                    w.move_to_stack_index_of(id, peer, index);
                }
            }
            w.activate(id);
            true
        })?;
        if !shown {
            return None;
        }
        self.reveal_pane(target.pane);
        self.remember_reading(target);
        self.focus = FocusTarget::Pane(target.pane);
        Some(vec![
            Effect::SaveSession,
            Effect::SaveReadingPreferences,
            Effect::Redraw,
        ])
    }

    pub(crate) fn reopen_closed_reading(&mut self) -> Vec<Effect> {
        while let Some(closed) = self.reading.closed.pop_back() {
            let target = closed.target;
            if self.forme_for_pane(target.pane) != Some(closed.forme)
                || !self
                    .graph_runtimes
                    .canvas(closed.forme.graph)
                    .is_some_and(|canvas| canvas.graph().get_node_by_id(target.member).is_some())
            {
                continue;
            }
            let Some(w) = self.workbench_for_pane(target.pane) else {
                continue;
            };
            if w.has_tile(target.id()) {
                continue;
            }
            let placement = closed
                .neighbors
                .iter()
                .copied()
                .find(|peer| w.has_tile(*peer))
                .zip(
                    closed
                        .neighbors
                        .iter()
                        .position(|&peer| peer == target.id()),
                );
            self.capture_scope_origin();
            let Some(mut effects) = self.show_reading_view(target, placement) else {
                self.reading.closed.push_back(closed);
                return vec![Effect::Redraw];
            };
            self.record_scope_reading(target.pane, target.member);
            if let Some(anchor) = closed.anchor {
                self.reading.anchors.insert(target, anchor.clone());
                effects.push(Effect::RestoreReadingAnchor { target, anchor });
            }
            effects.push(Effect::FocusPaneWindow(target.pane));
            return effects;
        }
        Vec::new()
    }
}
