use super::*;
use chirograph::document::{Binding, Bound, Index, Resolution};

#[derive(Default)]
pub(super) struct Review {
    next: usize,
    selected: Option<Bound>,
    candidate: Option<Target>,
}
impl Shell {
    /// Only explicit user actions change what's selected. The two endpoints
    /// of a link stay inspectable even when the other reading is closed.
    pub(super) fn browse_references(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        source: Uuid,
    ) -> Result<(), String> {
        let runtime = self.app.graph_runtimes.get(graph).ok_or("Map closed")?;
        let list = associations::associations(&runtime.canvas, source)?;
        let mut targets = vec![];
        for a in list {
            let fixed = |t| Bound {
                exact: t,
                binding: Binding::Fixed,
                native_id: None,
                quote: None,
            };
            let label = format!("{} {}", a.kind, a.value);
            targets.push((a.origin.unwrap_or_else(|| fixed(a.subject)), label));
            if let Some(t) = a.object {
                targets.push((
                    a.destination.unwrap_or_else(|| fixed(t)),
                    "→ linked target".into(),
                ));
            }
        }
        if targets.is_empty() {
            return Err("No saved references here".into());
        }
        let state = self.part_work.references.entry((pane, source)).or_default();
        let i = state.next % targets.len();
        let (bound, label) = &targets[i];
        state.next = i + 1;
        state.selected = Some(bound.clone());
        state.candidate = None;
        self.part_status(
            pane,
            format!(
                "{}/{} · {} · {:?} · {} / {} · Visit",
                i + 1,
                targets.len(),
                label,
                bound.binding,
                bound.exact.edition.resource,
                bound.exact.part
            ),
        );
        Ok(())
    }
    pub(super) fn visit_reference(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        source: Uuid,
    ) -> Result<(), String> {
        let review = self
            .part_work
            .references
            .get(&(pane, source))
            .ok_or("Select a reference using Refs")?;
        let bound = review
            .selected
            .clone()
            .ok_or("Select a reference using Refs")?;
        let approved = review.candidate.clone();
        let ed = &bound.exact.edition;
        let member = self
            .app
            .graph_runtimes
            .get(graph)
            .and_then(|r| r.canvas.graph().get_node_by_url(&ed.resource))
            .map(|(_, n)| n.id)
            .ok_or("Reference only · source absent")?;
        let reading = self.document_reading(
            graph,
            member,
            ed.representation == "observed" && ed.owner != "turnstone.graph",
        )?;
        let index = Index::new(&reading)?;
        let (target, notice) = match bound.resolve(Ok(Some(&index))) {
            Resolution::Exact(t) => (t, "Resolved"),
            Resolution::Candidate(t) if Some(&t) == approved.as_ref() => {
                (t, "Reviewed match · original unchanged")
            },
            Resolution::Candidate(t) => {
                let label = index.part(&t.part).ok_or("Missing part")?.label.clone();
                self.part_work
                    .references
                    .get_mut(&(pane, source))
                    .unwrap()
                    .candidate = Some(t);
                self.part_status(pane,format!("Possible match · {label} · Visit again to inspect without changing the reference"));
                return Ok(());
            },
            Resolution::Ambiguous => {
                return Err("Several matches · inspect the source before linking again".into());
            },
            Resolution::Missing => return Err("Reference only · part no longer present".into()),
            Resolution::Unavailable => {
                return Err("Reference only · original edition unavailable".into());
            },
            Resolution::Refused => return Err("Reference only · access refused".into()),
        };
        let view = self.app.graph_views.parts.get(pane);
        view.install(member, reading)?;
        self.restore_part_arrangement(pane, graph, member)?;
        self.app
            .graph_views
            .parts
            .get(pane)
            .reveal(member, &target)?;
        self.part_status(
            pane,
            format!("{} · {} / {}", notice, ed.resource, target.part),
        );
        Ok(())
    }
}
