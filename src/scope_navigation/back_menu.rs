use super::*;
use crate::panes::named::history::menu::{self, Jump, Stop};

impl App {
    pub(crate) fn back_stops(&self) -> Vec<Stop> {
        let next = self.scope_controls().back;
        if next.is_none() {
            return Vec::new();
        }
        let scope = &self.reading.scope;
        let mut pages = Vec::new();
        let local = self.compass_step(&self.scope_place(), false, true);
        match local
            .or_else(|| matches!(next, Some(HistoryTarget::Page)).then_some(CompassStep::Page))
        {
            Some(CompassStep::Reader(target)) => {
                if let Some(mut trail) = self.reading.trails.get(&target).cloned() {
                    while let Some(v) = trail.step(false) {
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
                    pages.extend(self.prior_addresses(from).into_iter().enumerate().map(
                        |(i, address)| Stop {
                            title: address.clone(),
                            jump: Jump::Surface {
                                from,
                                address,
                                distance: i + 1,
                            },
                        },
                    ));
                }
            },
            _ => {},
        }
        menu::rows(
            &scope.navigation,
            &scope.crossings,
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

    pub(crate) fn back_to(&mut self, stop: Stop) -> Vec<Effect> {
        // Menu callbacks can outlive the view or a pending load.
        if !self.back_stops().contains(&stop) {
            return vec![Effect::Redraw];
        }
        self.reading.scope.hint = None;
        match stop.jump {
            Jump::Reader { distance, .. } => match self.compass_reader() {
                Some(target) => self.step_reader_by(target, false, distance),
                None => vec![Effect::Redraw],
            },
            Jump::Surface { from, distance, .. } => self.jump_page(from, distance),
            Jump::Layout { distance, .. } => self.prior_arrangement(distance),
            Jump::Scope => self.scope_command(ScopeCommand::Navigate(ScopeDirection::Back)),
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
            .map(|_| trail.step(forward))
            .collect::<Option<Vec<_>>>()
        else {
            return vec![Effect::Redraw];
        };
        let Some(visit) = path.last() else {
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
        let anchor = trail.current_anchor().cloned();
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
        for visit in path {
            let scope = &mut self.reading.scope;
            if scope.crossing(forward).is_some()
                || !scope.navigation.destination(forward).is_some_and(|next| {
                    next.place.level == ScopeLevel::Document
                        && next.place.graph == visit.graph
                        && next.place.focus == Some(visit.member)
                        && next
                            .anchor
                            .as_ref()
                            .and_then(|a| a.view)
                            .unwrap_or(visit.member)
                            == visit.view.unwrap_or(visit.member)
                })
            {
                break;
            }
            scope.navigation.step(forward);
        }
        if let Some(anchor) = anchor {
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
