use super::*;
use crate::panes::named::history::menu::{self, Direction, Jump, Stop};

impl App {
    pub(crate) fn history_stops(&self, direction: Direction) -> Vec<Stop> {
        let forward = direction.forward();
        let controls = self.scope_controls();
        let next = if forward {
            controls.forward
        } else {
            controls.back
        };
        if next.is_none() {
            return Vec::new();
        }
        let scope = &self.reading.scope;
        let mut pages = Vec::new();
        let local = self.compass_step(&self.scope_place(), forward, true);
        match local
            .or_else(|| matches!(next, Some(HistoryTarget::Page)).then_some(CompassStep::Page))
        {
            Some(CompassStep::Reader(target)) => {
                if let Some(mut trail) = self.reading.trails.get(&target).cloned() {
                    while let Some(v) = trail.step(forward) {
                        let title = self
                            .graph_runtimes
                            .canvas(v.graph)
                            .and_then(|c| {
                                c.graph()
                                    .get_node_by_id(v.member)
                                    .map(|(key, _)| c.graph().node_display_label(key))
                            })
                            .unwrap_or_else(|| "Document".into());
                        pages.push(Stop {
                            direction,
                            title,
                            jump: Jump::Reader {
                                from: target.id(),
                                to: v.view.unwrap_or(v.member),
                                distance: pages.len() + 1,
                            },
                        });
                    }
                }
            },
            Some(CompassStep::Page) => {
                if let Some(from) = self
                    .compass_reader()
                    .map(ReadTarget::id)
                    .filter(|id| self.node_uses_web_surface(*id))
                    .or_else(|| {
                        self.browser_command_target()
                            .map(|(member, _)| self.focused_page_session(member))
                    })
                {
                    pages.extend(
                        self.history_addresses(from, direction)
                            .into_iter()
                            .enumerate()
                            .map(|(i, address)| Stop {
                                direction,
                                title: address.clone(),
                                jump: Jump::Surface {
                                    from,
                                    address,
                                    distance: i + 1,
                                },
                            }),
                    );
                }
            },
            _ => {},
        }
        menu::rows(
            &scope.navigation,
            &scope.crossings,
            direction,
            next,
            pages,
            |v, jump| {
                v.place.level == ScopeLevel::Document
                    && match jump {
                        Jump::Reader { to, .. } => {
                            v.anchor.as_ref().and_then(|a| a.view).or(v.place.focus) == Some(*to)
                        },
                        Jump::Surface { address, .. } => self
                            .graph_runtimes
                            .canvas(v.place.graph)
                            .and_then(|c| c.graph().get_node_by_id(v.place.focus?))
                            .is_some_and(|(_, n)| n.url() == address.as_str()),
                        _ => false,
                    }
            },
            |v| self.scope_label(&v.place),
        )
    }

    pub(crate) fn history_to(&mut self, stop: Stop) -> Vec<Effect> {
        // Menu callbacks can outlive the view or a pending load.
        if !self.history_stops(stop.direction).contains(&stop) {
            return vec![Effect::Redraw];
        }
        self.reading.scope.hint = None;
        match stop.jump {
            Jump::Reader { distance, .. } => match self.compass_reader() {
                Some(target) => self.step_reader_by(target, stop.direction.forward(), distance),
                None => vec![Effect::Redraw],
            },
            Jump::Surface { from, distance, .. } => self.jump_page(from, stop.direction, distance),
            Jump::Layout { distance, .. } => {
                self.traverse_arrangement(stop.direction.forward(), distance)
            },
            Jump::Scope => self.scope_command(ScopeCommand::Navigate(stop.direction.scope())),
        }
    }

    pub(crate) fn step_reader_by(
        &mut self,
        target: ReadTarget,
        forward: bool,
        distance: usize,
    ) -> Vec<Effect> {
        let Some(mut trail) = self.reading.trails.get(&target).cloned() else {
            return vec![Effect::Redraw];
        };
        let Some(path) = (0..distance)
            .map(|_| Some((trail.step(forward)?, trail.current_anchor().cloned())))
            .collect::<Option<Vec<_>>>()
        else {
            return vec![Effect::Redraw];
        };
        let Some((visit, anchor)) = path.last() else {
            return vec![Effect::Redraw];
        };
        if self.graph_for_pane(target.pane) != Some(visit.graph)
            || !self
                .graph_runtimes
                .canvas(visit.graph)
                .is_some_and(|canvas| canvas.graph().get_node_by_id(visit.member).is_some())
        {
            return vec![Effect::Redraw];
        }
        let destination = ReadTarget {
            pane: target.pane,
            member: visit.member,
            view: visit.view,
            detached: false,
        };
        let Some(mut effects) = self.show_reading_view(destination, None) else {
            return vec![Effect::Redraw];
        };
        self.reading.trails.insert(destination, trail);
        let scope = &mut self.reading.scope;
        menu::align_reader(
            &mut scope.navigation,
            &scope.crossings,
            forward,
            &path,
            |next, (visit, _)| {
                next.place.level == ScopeLevel::Document
                    && next.place.graph == visit.graph
                    && next.place.focus == Some(visit.member)
                    && next
                        .anchor
                        .as_ref()
                        .and_then(|a| a.view)
                        .unwrap_or(visit.member)
                        == visit.view.unwrap_or(visit.member)
            },
            |here, (visit, anchor)| {
                here.place = here.place.reading(visit.graph, visit.member);
                let bookmark = here.anchor.get_or_insert_default();
                bookmark.reader = Some(target.pane);
                bookmark.view = Some(visit.view.unwrap_or(visit.member));
                bookmark.reading = anchor.clone();
            },
        );
        if let Some(anchor) = anchor.clone() {
            self.reading.anchors.insert(destination, anchor.clone());
            effects.push(Effect::RestoreReadingAnchor {
                target: destination,
                anchor,
            });
        }
        self.capture_scope_origin();
        effects
    }
}
