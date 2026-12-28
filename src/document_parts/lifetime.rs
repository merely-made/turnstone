//! A reading belongs to one incarnation of one Map member. Editing its
//! title or moving the node preserves it. Navigation and remove/re-add do not.
//! Capture the *node* URL: a deposit's edition may use a different canonical URI.
use super::*;
use kernel::graph::{Graph, SurfaceNodeLifetime};

pub(super) type MemberBinding = (SurfaceNodeLifetime, String);

impl View {
    pub fn revalidate(&mut self, graph: &Graph) {
        if self.maps.is_empty() && self.bindings.is_empty() {
            return;
        }
        let mut retired = Vec::new();
        for &id in self.maps.keys() {
            let Some((_, node)) = graph.get_node_by_id(id) else {
                retired.push(id);
                continue;
            };
            let Some(stamp) = graph.surface_node_lifetime(id) else {
                retired.push(id);
                continue;
            };
            let (old, address) = self
                .bindings
                .entry(id)
                .or_insert_with(|| (stamp, node.url().to_owned()));
            if *old != stamp || *address != node.url() {
                retired.push(id);
            }
        }
        // A closed panel may still draw its crossing links even after its
        // rows have been evicted under the closed-document cache budget.
        for (&id, (stamp, address)) in &self.bindings {
            if !self.maps.contains_key(&id)
                && (graph.surface_node_lifetime(id) != Some(*stamp)
                    || !graph
                        .get_node_by_id(id)
                        .is_some_and(|(_, n)| n.url() == address))
            {
                retired.push(id);
            }
        }
        for id in retired {
            self.retire_member(id);
        }
    }

    pub(super) fn retire_member(&mut self, id: Uuid) {
        self.retire_selection(id);
        self.bindings.remove(&id);
        self.visible.retain(|&m| m != id);
        self.closed.retain(|&m| m != id);
        self.crossing.remove(&id);
        self.annotations.remove(&id);
        #[cfg(target_arch = "wasm32")]
        self.references.remove(&id);
        self.generation += 1;
        self.buttons.clear();
        self.drag = None;
        let Some(map) = self.maps.remove(&id) else {
            return;
        };
        let belongs = |t: &Target| t.edition == *map.edition();
        let selected = self.ordered.iter().any(belongs);
        if selected {
            // Don't silently turn a pending multi-document gesture into a
            // different choice by keeping just the still-valid selections.
            self.ordered.clear();
            for other in self.maps.values_mut() {
                other.selected.clear();
            }
        }
        self.jobs.retain(|job| !match job {
            Job::Expand(m, _)
            | Job::Read(m, _)
            | Job::FromRead(m)
            | Job::Return(m)
            | Job::Members(m, _)
            | Job::Ungroup(m)
            | Job::ClipsHere(m)
            | Job::Browse(m)
            | Job::Visit(m)
            | Job::Undo(m)
            | Job::Remember(m) => *m == id,
            #[cfg(all(feature = "authoring", not(target_arch = "wasm32")))]
            Job::Pair(m) => *m == id,
            #[cfg(target_arch = "wasm32")]
            Job::EditNote(m, t) => *m == id || belongs(t),
            Job::Group(nodes) => nodes.contains(&id),
            Job::Clip(ts, _) | Job::Copy(ts) => ts.iter().any(belongs),
            Job::Crop(crop) => selected || belongs(&crop.target),
            Job::Insert(t) | Job::OpenLink(t) | Job::Note(t, _) | Job::Tag(t, _) => belongs(t),
            Job::Link(a, b) => belongs(a) || belongs(b),
        });
        if self.active == Some(id) || selected {
            if self.active == Some(id) {
                self.active = self.visible.last().copied();
            }
            self.input = None;
            self.current = None;
            self.status = "Document changed · reopen Parts".into();
        }
    }
}

impl Views {
    /// Called before a queued action leaves the UI, even if a graph mutation
    /// happened after pointer-down and no replacement frame has painted yet.
    pub fn drain_current<'a>(
        &mut self,
        mut graph_for: impl FnMut(PaneId) -> Option<&'a Graph>,
    ) -> Vec<(PaneId, Job)> {
        for (&pane, view) in &mut self.panes {
            if view.jobs.is_empty() {
                continue;
            }
            if let Some(graph) = graph_for(pane) {
                view.revalidate(graph);
            } else {
                view.jobs.clear();
            }
        }
        self.drain()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::document::{Edition, Part};
    use kernel::graph::apply::{self, GraphDelta, apply_graph_delta};

    fn expand(view: &mut View, member: Uuid, resource: &str) -> Target {
        let mut doc = Reading::new(Edition::new("owner", resource, "r1", "text"));
        doc.push(None, Part::new("body", "text", "private selection"));
        let target = Target::part(&doc.edition, "body");
        view.install(member, doc).unwrap();
        assert!(view.status.starts_with("1 part · "));
        view.reveal(member, &target).unwrap();
        target
    }

    #[test]
    fn address_change_retires_overlay_and_queued_commands_not_other_map_members() {
        let mut graph = Graph::new();
        let (a, b, pane) = (Uuid::new_v4(), Uuid::new_v4(), PaneId(7));
        let key = apply::add_node(&mut graph, Some(a), "file:///a".into(), Default::default());
        apply::add_node(&mut graph, Some(b), "file:///b".into(), Default::default());
        let mut views = Views::default();
        let v = views.get(pane);
        let other = expand(v, b, "file:///b");
        let old = expand(v, a, "file:///a");
        v.revalidate(&graph);
        let path = views
            .commands(pane)
            .into_iter()
            .find(|(_, l)| l.contains("private selection"))
            .unwrap()
            .0;
        let v = views.get(pane);
        v.add_target(other.clone()).unwrap();
        v.input = Some(("Note", "unsaved private note".into()));
        v.drag = Some((Hit::Open(a), [1., 1.], [2., 2.]));
        v.buttons
            .push((BoardRect::new(0., 0., 10., 4.), Hit::Open(a)));
        v.show_associations(a, &[]);
        v.jobs = vec![
            Job::Insert(old.clone()),
            Job::Copy(vec![other.clone(), old]),
            Job::Group(vec![b, a]),
            Job::Read(a, None),
            Job::Remember(b),
        ];
        apply_graph_delta(
            &mut graph,
            GraphDelta::SetNodeUrl {
                key,
                new_url: "file:///other".into(),
            },
        );
        let jobs = views.drain_current(|_| Some(&graph));
        assert!(matches!(jobs.as_slice(), [(_,Job::Remember(m))] if *m==b));
        assert!(!views.perform(pane, &path));
        let v = views.get(pane);
        assert!(!v.maps.contains_key(&a));
        assert!(v.maps.contains_key(&b));
        assert_eq!(v.active, Some(b));
        assert!(v.ordered.is_empty() && v.maps[&b].selected.is_empty());
        assert!(
            v.current.is_none() && v.input.is_none() && v.buttons.is_empty() && v.drag.is_none()
        );
        assert!(!v.crossing.contains_key(&a) && !v.annotations.contains_key(&a));
        assert!(v.key(Some(a), "p"));
        assert!(matches!(views.drain().as_slice(),[(_,Job::Expand(m,false))] if *m==a));
    }

    #[test]
    fn recreation_with_same_address_retires_closed_cache_but_title_edits_do_not() {
        let mut graph = Graph::new();
        let member = Uuid::new_v4();
        let key = apply::add_node(
            &mut graph,
            Some(member),
            "file:///a".into(),
            Default::default(),
        );
        let mut view = View::default();
        view.limits.cached_parts = 10;
        expand(&mut view, member, "urn:canonical:selection");
        view.revalidate(&graph);
        view.command(member, "Close");
        apply_graph_delta(
            &mut graph,
            GraphDelta::SetNodeTitle {
                key,
                title: "Renamed".into(),
            },
        );
        view.revalidate(&graph);
        assert!(view.maps.contains_key(&member));
        apply_graph_delta(&mut graph, GraphDelta::RemoveNode { key });
        apply::add_node(
            &mut graph,
            Some(member),
            "file:///a".into(),
            Default::default(),
        );
        view.revalidate(&graph);
        assert!(view.maps.is_empty() && view.closed.is_empty());
    }
}
