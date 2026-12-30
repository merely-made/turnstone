use super::*;

impl App {
    pub(crate) fn scope_label(&self, place: &ScopePlace<GraphId, Uuid>) -> String {
        let member = place.focus.and_then(|id| {
            self.graph_runtimes.canvas(place.graph).and_then(|c| {
                c.graph()
                    .get_node_by_id(id)
                    .map(|(k, _)| c.graph().node_display_label(k))
            })
        });
        match place.level {
            ScopeLevel::Document => member.unwrap_or_else(|| "Document".into()),
            ScopeLevel::Forme(_) => "Reading layout".into(),
            ScopeLevel::Neighborhood => format!(
                "Neighborhood of {}",
                place
                    .root
                    .and_then(|id| self.graph_runtimes.canvas(place.graph).and_then(|c| c
                        .graph()
                        .get_node_by_id(id)
                        .map(|(k, _)| c.graph().node_display_label(k))))
                    .unwrap_or_else(|| "document".into())
            ),
            ScopeLevel::Graph => self
                .sessions
                .iter()
                .find(|(_, m)| m.root_graph_id == place.graph)
                .map(|(id, _)| self.session_label(id))
                .unwrap_or_else(|| "Document graph".into()),
            ScopeLevel::Overmap => "Meres".into(),
        }
    }
    pub(crate) fn scope_controls(&self) -> ScopeControls<HistoryTarget> {
        let current = self.scope_place();
        let target = |forward| {
            self.compass_step(&current, forward, false)
                .map(|step| match step {
                    CompassStep::Page | CompassStep::Reader(_) => HistoryTarget::Page,
                    CompassStep::Arrangement(visit, edge) => HistoryTarget::Trail(if forward {
                        edge["name"]
                            .as_str()
                            .unwrap_or("Next arrangement")
                            .to_owned()
                    } else if visit.place.level == ScopeLevel::Document {
                        format!("{} · previous layout", self.scope_label(&visit.place))
                    } else {
                        "Previous layout".to_owned()
                    }),
                    CompassStep::Trail(visit) => {
                        HistoryTarget::Trail(self.scope_label(&visit.place))
                    },
                })
        };
        ScopeControls {
            back: target(false),
            forward: target(true),
            up: current.up().map(|p| self.scope_label(&p)),
            down: current.down().map(|p| self.scope_label(&p)),
            hint: self.reading.scope.hint,
        }
    }
    pub(crate) fn scope_crumbs(&self) -> Vec<ScopeCrumb> {
        let place = self.scope_place();
        let trail = place.trail();
        let nested = trail
            .iter()
            .filter(|p| p.level == ScopeLevel::Neighborhood)
            .count()
            > 1;
        let last = trail.len().saturating_sub(1);
        trail
            .into_iter()
            .enumerate()
            .map(|(index, destination)| ScopeCrumb {
                label: if destination.level == ScopeLevel::Neighborhood && !nested {
                    "Neighborhood".into()
                } else {
                    self.scope_label(&destination)
                },
                target: ScopeDestination::Place(destination),
                current: index == last,
            })
            .collect()
    }
}
