use super::*;

impl App {
    pub(crate) fn scope_place(&self) -> ScopePlace<GraphId, Uuid> {
        let held = self
            .reading
            .scope
            .navigation
            .current()
            .map(|v| v.place.clone());
        if self.active_pane.is_some_and(|p| {
            !matches!(
                self.pane_content(p),
                Some(PaneContent::Workbench | PaneContent::Orrery | PaneContent::Overmap(_))
            )
        }) {
            if let Some(place) = held {
                return place;
            }
        }
        if self
            .active_pane
            .is_some_and(|p| matches!(self.pane_content(p), Some(PaneContent::Overmap(_))))
        {
            if let Some(place) = held {
                return place.project(ScopeLevel::Overmap, None, place.focus);
            }
        }
        let reader = self
            .active_pane
            .filter(|p| self.pane_content(*p) == Some(&PaneContent::Workbench));
        let graph = self
            .active_pane
            .and_then(|p| self.graph_for_pane(p))
            .or_else(|| held.as_ref().map(|p| p.graph))
            .unwrap_or_else(|| self.graph_runtimes.active_graph());
        let member = if reader.is_some() {
            self.browser_command_target().map(|(m, _)| m)
        } else {
            self.graph_pane_for_navigation(graph)
                .and_then(|p| self.graph_pane_focused_member(p))
        };
        let mut place = held.filter(|p| p.graph == graph).unwrap_or(ScopePlace {
            level: ScopeLevel::Graph,
            graph,
            root: member,
            focus: member,
            contexts: None,
        });
        if reader.is_some() {
            if let Some(member) = member {
                if place.level != ScopeLevel::Document || place.focus != Some(member) {
                    place = place.reading(graph, member);
                }
            } else {
                place = place.project(ScopeLevel::Graph, None, None);
            }
        } else {
            if let Some(pane) = self
                .active_pane
                .filter(|p| self.pane_content(*p) == Some(&PaneContent::Orrery))
            {
                if let Some(root) = self.graph_views.neighborhood_root(pane) {
                    place = place.project(ScopeLevel::Neighborhood, Some(root), member);
                } else if !matches!(place.level, ScopeLevel::Forme(_)) {
                    place = place.project(ScopeLevel::Graph, None, member);
                }
            } else if matches!(place.level, ScopeLevel::Document | ScopeLevel::Overmap) {
                place = place.project(ScopeLevel::Graph, None, member);
            }
            if let Some(member) = member {
                place.select(member);
            }
        }
        place
    }

    pub(crate) fn scope_visit(&self) -> Visit {
        let place = self.scope_place();
        let camera = self
            .graph_pane_for_navigation(place.graph)
            .and_then(|p| self.graph_views.viewport(p))
            .map(|v| ScopeCamera {
                x: v.offset.0,
                y: v.offset.1,
                zoom: v.zoom,
            });
        let reader = self
            .active_pane
            .filter(|p| self.pane_content(*p) == Some(&PaneContent::Workbench))
            .or(self.reading.scope.reader);
        let target = reader
            .zip(place.focus)
            .map(|(pane, member)| self.read_target_for_document(pane, member));
        let anchor = target.and_then(|t| self.reading.anchors.get(&t).cloned());
        let map = self.graph_pane_for_navigation(place.graph);
        cambium::scope_navigation::ScopeVisit {
            place,
            camera,
            anchor: Some(ScopeBookmark {
                reader,
                view: target.map(|t| t.id()),
                map,
                reading: anchor,
            }),
        }
    }

    pub(crate) fn record_scope_reading(&mut self, pane: PaneId, member: Uuid) {
        if self.reading.scope.restoring {
            return;
        }
        let Some(graph) = self.graph_for_pane(pane) else {
            return;
        };
        self.reading.scope.reader = Some(pane);
        let current = self
            .reading
            .scope
            .navigation
            .current()
            .map(|v| v.place.clone());
        let place = current
            .map(|p| p.reading(graph, member))
            .unwrap_or(ScopePlace {
                level: ScopeLevel::Document,
                graph,
                root: Some(member),
                focus: Some(member),
                contexts: None,
            });
        let target = self.read_target_for_document(pane, member);
        let anchor = self.reading.anchors.get(&target).cloned();
        self.reading
            .scope
            .navigation
            .visit(cambium::scope_navigation::ScopeVisit {
                place,
                camera: None,
                anchor: Some(ScopeBookmark {
                    reader: Some(pane),
                    view: Some(target.id()),
                    map: self
                        .reading
                        .scope
                        .navigation
                        .current()
                        .and_then(|v| v.anchor.as_ref())
                        .and_then(|b| b.map)
                        .filter(|map| {
                            self.graph_for_pane(*map) == Some(graph)
                                && self.forme_for_pane(*map) == self.forme_for_pane(pane)
                        })
                        .or_else(|| self.graph_pane_for_navigation(graph)),
                    reading: anchor,
                }),
            });
    }

    pub(crate) fn scope_command(&mut self, command: ScopeCommand) -> Vec<Effect> {
        self.scope_command_for_reader(command, None)
    }

    pub(crate) fn scope_command_for_reader(
        &mut self,
        command: ScopeCommand,
        requested_reader: Option<PaneId>,
    ) -> Vec<Effect> {
        if command == ScopeCommand::EditLocation {
            return self.edit_scope_location();
        }
        if let ScopeCommand::Hint(hint) = command {
            self.reading.scope.hint = hint;
            return vec![Effect::Redraw];
        }
        if self.reading.scope.pending.is_some() {
            return vec![Effect::Redraw];
        }
        let origin = self.scope_visit();
        let history = match command {
            ScopeCommand::Navigate(ScopeDirection::Back) => Some(false),
            ScopeCommand::Navigate(ScopeDirection::Forward) => Some(true),
            _ => None,
        };
        let trail = if let Some(forward) = history {
            match self.compass_step(&origin.place, forward, false) {
                Some(CompassStep::Arrangement(..)) => return self.traverse_arrangement(forward, 1),
                Some(CompassStep::Reader(target)) => return self.reader_step(target, forward),
                Some(CompassStep::Page) if forward => return self.nav_forward(),
                Some(CompassStep::Page) => return self.nav_back(),
                Some(CompassStep::Trail(visit)) => Some(visit.clone()),
                None => return vec![Effect::Redraw],
            }
        } else {
            None
        };
        if origin.place.level == ScopeLevel::Document {
            self.reading.scope.reader = self.active_pane.or(self.reading.scope.reader);
        }
        self.reading.scope.navigation.capture(origin.clone());
        let destination = trail.or_else(|| {
            let place = match command {
                ScopeCommand::Navigate(ScopeDirection::Up) => origin.place.up(),
                ScopeCommand::Navigate(ScopeDirection::Down) => origin.place.down(),
                ScopeCommand::To(ref destination) => {
                    destination.resolve(&origin.place).filter(|p| {
                        p != &origin.place
                            || requested_reader.is_some_and(|reader| {
                                origin.anchor.as_ref().and_then(|b| b.reader) != Some(reader)
                            })
                    })
                },
                _ => None,
            };
            place.map(|place| {
                let saved = self
                    .reading
                    .scope
                    .navigation
                    .saved_matching(|p| p.same_scope(&place))
                    .filter(|v| {
                        requested_reader.is_none_or(|reader| {
                            v.anchor.as_ref().and_then(|b| b.reader) == Some(reader)
                        })
                    });
                cambium::scope_navigation::ScopeVisit {
                    camera: saved.and_then(|v| v.camera),
                    anchor: Some(ScopeBookmark {
                        reader: requested_reader
                            .or_else(|| {
                                saved.and_then(|v| v.anchor.as_ref()).and_then(|b| b.reader)
                            })
                            .or_else(|| origin.anchor.as_ref().and_then(|b| b.reader)),
                        view: saved.and_then(|v| v.anchor.as_ref()).and_then(|b| b.view),
                        reading: saved
                            .and_then(|v| v.anchor.as_ref())
                            .and_then(|a| a.reading.clone()),
                        ..origin.anchor.clone().unwrap_or_default()
                    }),
                    place,
                }
            })
        });
        let Some(destination) = destination else {
            return vec![Effect::Redraw];
        };
        if destination.place.level != ScopeLevel::Overmap
            && self
                .graph_pane_for_navigation(destination.place.graph)
                .is_none()
        {
            if let Some(id) = self
                .sessions
                .iter()
                .find(|(_, m)| m.root_graph_id == destination.place.graph)
                .map(|(id, _)| id)
            {
                self.reading.scope.pending = Some((destination, history));
                return vec![Effect::SwitchSession { id }];
            }
        }
        self.reading.scope.restoring = true;
        let previous_graph = if origin.place.level == ScopeLevel::Overmap {
            self.reading
                .scope
                .navigation
                .destination(false)
                .filter(|visit| visit.place.level != ScopeLevel::Overmap)
                .map_or_else(
                    || self.graph_runtimes.active_graph(),
                    |visit| visit.place.graph,
                )
        } else {
            origin.place.graph
        };
        let effects = self.apply_scope_visit(&destination, Some(previous_graph));
        self.reading.scope.restoring = false;
        let Some(mut effects) = effects else {
            return vec![Effect::Redraw];
        };
        if let Some(forward) = history {
            self.reading.scope.navigation.step(forward);
        } else {
            self.reading.scope.navigation.visit(destination);
        }
        self.reading.scope.hint = None;
        effects.extend([
            Effect::SaveReadingPreferences,
            Effect::SaveSession,
            Effect::Redraw,
        ]);
        effects
    }

    pub(crate) fn record_scope_current(&mut self) {
        if !self.reading.scope.restoring {
            let visit = self.scope_visit();
            self.reading.scope.navigation.visit(visit);
        }
    }

    pub(crate) fn capture_scope_origin(&mut self) {
        if !self.reading.scope.restoring {
            let visit = self.scope_visit();
            self.reading.scope.navigation.capture(visit);
        }
    }

    pub(crate) fn retain_scope_anchor(
        &mut self,
        target: ReadTarget,
        anchor: &tabard::ReadingAnchor,
    ) -> bool {
        let Some(mut visit) = self
            .reading
            .scope
            .navigation
            .current()
            .cloned()
            .filter(|v| {
                v.place.level == ScopeLevel::Document
                    && v.place.focus == Some(target.member)
                    && self.graph_for_pane(target.pane) == Some(v.place.graph)
            })
        else {
            return false;
        };
        let bookmark = visit.anchor.get_or_insert_with(Default::default);
        if bookmark.reader.is_some_and(|p| p != target.pane)
            || bookmark.view.is_some_and(|view| view != target.id())
            || bookmark.reading.as_ref() == Some(anchor)
        {
            return false;
        }
        bookmark.reader = Some(target.pane);
        bookmark.view = Some(target.id());
        bookmark.reading = Some(anchor.clone());
        self.reading.scope.navigation.capture(visit);
        true
    }

    pub(crate) fn select_scope_mere(&mut self, id: crate::panes::SessionId) -> Vec<Effect> {
        if !self
            .active_pane
            .is_some_and(|p| matches!(self.pane_content(p), Some(PaneContent::Overmap(_))))
        {
            return self.update(Action::SwitchSession(id));
        }
        let Some(graph) = self.sessions.get(id).map(|m| m.root_graph_id) else {
            return vec![Effect::Redraw];
        };
        let mut visit = self.scope_visit();
        if visit.place.graph != graph {
            visit.place.graph = graph;
            visit.place.root = None;
            visit.place.focus = None;
            visit.anchor = None;
            visit.camera = None;
        }
        self.reading.scope.navigation.capture(visit);
        vec![Effect::SaveReadingPreferences, Effect::Redraw]
    }

    pub(crate) fn enter_scope_session(&mut self, id: crate::panes::SessionId) {
        self.capture_scope_origin();
        if let Some(graph) = self.sessions.get(id).map(|m| m.root_graph_id) {
            let place = ScopePlace {
                level: ScopeLevel::Graph,
                graph,
                root: None,
                focus: None,
                contexts: None,
            };
            let visit = self
                .reading
                .scope
                .navigation
                .saved_matching(|p| p.same_scope(&place))
                .cloned()
                .unwrap_or(cambium::scope_navigation::ScopeVisit {
                    place,
                    camera: None,
                    anchor: None,
                });
            self.reading.scope.pending = Some((visit, None));
        }
    }

    pub(crate) fn restore_scope_after_session(&mut self) -> Vec<Effect> {
        let pending = self.reading.scope.pending.take();
        // The personal workspace already restored the active tabs, focus
        // and publisher. Replaying one place here can reveal a hidden Map
        // or replace the selected tab of a restored arrangement.
        if pending.is_none() && self.active_pane.is_some()
            && [false, true].into_iter().any(|forward| self.reading.scope.crossing(forward).is_some())
        {
            return self.arrangement_anchors();
        }
        let visit = pending
            .as_ref()
            .map(|(v, _)| v.clone())
            .or_else(|| self.reading.scope.navigation.current().cloned());
        let Some(mut visit) = visit else {
            return Vec::new();
        };
        if pending.is_none() && visit.place.level == ScopeLevel::Document {
            let reader = visit
                .anchor
                .as_ref()
                .and_then(|b| b.reader)
                .or(self.reading.scope.reader);
            if let Some(anchor) = reader
                .zip(visit.place.focus)
                .and_then(|(pane, member)| {
                    self.reading
                        .anchors
                        .get(&self.read_target_for_document(pane, member))
                })
                .cloned()
            {
                visit.anchor.get_or_insert_with(Default::default).reading = Some(anchor);
            }
        }
        self.reading.scope.restoring = true;
        let restored = self.apply_scope_visit(&visit, None);
        self.reading.scope.restoring = false;
        let Some(mut effects) = restored else {
            return Vec::new();
        };
        if let Some((visit, history)) = pending {
            if let Some(forward) = history {
                self.reading.scope.navigation.step(forward);
            } else {
                self.reading.scope.navigation.visit(visit);
            }
        } else {
            let current = self.scope_visit();
            self.reading.scope.navigation.capture(current);
        }
        effects.push(Effect::SaveReadingPreferences);
        effects
    }
}
