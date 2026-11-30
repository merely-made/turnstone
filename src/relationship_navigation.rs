// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Navigation and explicit assertion edits over the workspace graph.
use crate::{action::Effect, app::App, panes::GraphId};
use cartography::canvas::Canvas;
use kernel::graph::{Graph, RelationClaim};
use kernel::workspace;
use mere::{
    model::{SemanticStatement, SemanticStatementSpec},
    profile::intern::TermId,
};
use uuid::Uuid;

pub type RelationshipTarget = incipit::navigation::RelationshipTarget<GraphId>;
pub type RelationshipRow = incipit::navigation::RelationshipRow<GraphId>;
pub use incipit::navigation::relationships;

pub(crate) use graphshell::product::{EDITABLE_RELATIONS, relation_label};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RelationshipSource {
    graph: GraphId,
    runtime: Uuid,
    pub(crate) member: Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditableAssertion {
    pub(crate) id: String,
    pub(crate) member: Uuid,
    pub(crate) incoming: bool,
    pub(crate) predicate: TermId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelationshipEdit {
    Add {
        source: RelationshipSource,
        member: Uuid,
        predicate: TermId,
    },
    Change {
        source: RelationshipSource,
        assertion: EditableAssertion,
        predicate: TermId,
    },
    Remove {
        source: RelationshipSource,
        assertion: EditableAssertion,
    },
}

fn editable_assertions(
    graph: &Graph,
    source: Uuid,
) -> impl Iterator<Item = (EditableAssertion, &SemanticStatement)> + '_ {
    let author = graph.write_author().asserter_iri();
    graph
        .get_node_key_by_id(source)
        .into_iter()
        .flat_map(move |source| {
            graph
                .projected_outgoing_relations(source)
                .map(|(member, _, relation)| (member, false, relation))
                .chain(
                    graph
                        .projected_incoming_relations(source)
                        .map(|(member, _, relation)| (member, true, relation)),
                )
                .filter(move |(member, _, _)| *member != source)
        })
        .flat_map(|(member, incoming, relation)| {
            relation
                .payload()
                .held_assertions()
                .map(move |statement| (member, incoming, statement))
        })
        .filter_map(move |(member, incoming, statement)| {
            if statement.provenance_iri.as_deref() != Some(author.as_str())
                || !Canvas::default_withdraw_policy(statement)
            {
                return None;
            }
            let predicate = EDITABLE_RELATIONS
                .into_iter()
                .find(|id| workspace::iri(*id) == statement.predicate)?;
            let member = graph.get_node(member)?.id;
            Some((
                EditableAssertion {
                    id: statement.statement_id.clone(),
                    member,
                    incoming,
                    predicate,
                },
                statement,
            ))
        })
}

impl App {
    fn relationship_pane_graph(&self, focused: Option<Uuid>) -> Option<GraphId> {
        self.active_pane.and_then(|pane| {
            let context = if self.has_pane_binding(pane) {
                self.pane_bound_context(pane)
            } else {
                self.pane_context.resolve_context(
                    pane,
                    &crate::panes::ContextBinding::Own,
                    crate::panes::SourceSelector::Graph,
                )
            };
            context
                .filter(|context| context.member == focused)
                .and_then(|context| context.graph)
        })
    }

    pub(crate) fn relationship_graph(&self, focused: Option<Uuid>) -> GraphId {
        focused
            .and_then(|member| self.pane_or_unique_member_graph(member))
            .or_else(|| self.relationship_pane_graph(focused))
            .or_else(|| {
                focused.and_then(|member| self.graph_runtimes.graph_containing_member(member))
            })
            .or_else(|| self.active_pane.and_then(|pane| self.graph_for_pane(pane)))
            .unwrap_or_else(|| self.graph_runtimes.active_graph())
    }

    fn relationship_source(&self, graph: GraphId, member: Uuid) -> Option<RelationshipSource> {
        let runtime = self.graph_runtimes.get(graph)?;
        if matches!(
            &runtime.persistence,
            crate::session_persistence::SessionPersistence::Refused { .. }
        ) {
            return None;
        }
        runtime.canvas.graph().get_node_key_by_id(member)?;
        Some(RelationshipSource {
            graph,
            runtime: runtime.instance,
            member,
        })
    }

    pub(crate) fn pane_or_unique_member_graph(&self, member: Uuid) -> Option<GraphId> {
        let pane_graphs = [
            self.relationship_pane_graph(Some(member)),
            self.active_pane.and_then(|pane| self.graph_for_pane(pane)),
        ];
        for graph in pane_graphs.into_iter().flatten() {
            if self
                .graph_runtimes
                .canvas(graph)
                .is_some_and(|canvas| canvas.graph().get_node_key_by_id(member).is_some())
            {
                return Some(graph);
            }
        }
        // A Surface UUID can occur in more than one loaded graph. Without a
        // pane owner a write needs one unambiguous runtime.
        let mut owners = self
            .graph_runtimes
            .iter()
            .filter(|runtime| runtime.canvas.graph().get_node_key_by_id(member).is_some());
        let owner = owners.next()?;
        owners.next().is_none().then_some(owner.graph)
    }

    pub(crate) fn focused_relationship_source(
        &self,
        graph: GraphId,
        member: Uuid,
    ) -> Option<RelationshipSource> {
        if self.pane_or_unique_member_graph(member) != Some(graph) {
            return None;
        }
        self.graph_snapshot_save_effect(graph)?;
        self.relationship_source(graph, member)
    }

    pub(crate) fn editable_relationship_assertions(
        &self,
        source: RelationshipSource,
    ) -> Vec<EditableAssertion> {
        let Some(canvas) = self.graph_runtimes.canvas(source.graph) else {
            return Vec::new();
        };
        let mut assertions: Vec<_> = editable_assertions(canvas.graph(), source.member)
            .map(|(assertion, _)| assertion)
            .collect();
        assertions.sort_by(|a, b| {
            a.predicate
                .cmp(&b.predicate)
                .then(a.member.cmp(&b.member))
                .then(a.id.cmp(&b.id))
        });
        assertions
    }

    pub(crate) fn edit_relationship(&mut self, edit: RelationshipEdit) -> Vec<Effect> {
        let (source, member) = match &edit {
            RelationshipEdit::Add { source, member, .. } => (*source, *member),
            RelationshipEdit::Change {
                source, assertion, ..
            }
            | RelationshipEdit::Remove { source, assertion } => (*source, assertion.member),
        };
        let focused = self.browser_command_target().map(|(member, _)| member);
        if focused != Some(source.member)
            || source.member == member
            || self.focused_relationship_source(source.graph, source.member) != Some(source)
        {
            return vec![Effect::Redraw];
        }
        let Some(save) = self.graph_snapshot_save_effect(source.graph) else {
            return vec![Effect::Redraw];
        };
        let Some(canvas) = self.graph_runtimes.canvas_mut(source.graph) else {
            return vec![Effect::Redraw];
        };
        let changed = canvas.ingest_graph(|graph| {
            let Some(from) = graph.get_node_key_by_id(source.member) else {
                return false;
            };
            let Some(to) = graph.get_node_key_by_id(member) else {
                return false;
            };
            let (assertion, predicate) = match edit {
                RelationshipEdit::Add { predicate, .. } => {
                    return EDITABLE_RELATIONS.contains(&predicate)
                        && kernel::graph::apply::assert_relation(
                            graph,
                            from,
                            to,
                            RelationClaim::of(predicate),
                        )
                        .is_some();
                },
                RelationshipEdit::Change {
                    assertion,
                    predicate,
                    ..
                } => {
                    if !EDITABLE_RELATIONS.contains(&predicate) || predicate == assertion.predicate
                    {
                        return false;
                    }
                    (assertion, Some(predicate))
                },
                RelationshipEdit::Remove { assertion, .. } => (assertion, None),
            };
            let Some(statement) = editable_assertions(graph, source.member)
                .find_map(|(current, statement)| (current == assertion).then(|| statement.clone()))
            else {
                return false;
            };
            let (from, to) = if assertion.incoming {
                (to, from)
            } else {
                (from, to)
            };
            if let Some(predicate) = predicate {
                let spec = SemanticStatementSpec {
                    predicate: workspace::iri(predicate).into(),
                    label: statement.label,
                    basis: statement.basis,
                    graph_scope: statement.graph_scope,
                    provenance_iri: statement.provenance_iri,
                    asserted_at_ms: None,
                };
                if graph.try_assert_relation_statement(from, to, spec).is_err() {
                    return false;
                }
            }
            // Admission above resolved this exact held handle and both endpoints
            // against the live graph. No other writer runs within this edit.
            graph.withdraw_semantic_assertion_for_pair(from, to, &assertion.id)
        });
        if changed {
            vec![save, Effect::Redraw]
        } else {
            vec![Effect::Redraw]
        }
    }

    pub(crate) fn valid_relationship(&self, target: RelationshipTarget) -> bool {
        self.graph_runtimes
            .canvas(target.graph)
            .is_some_and(|canvas| {
                relationships(target.graph, canvas.graph(), target.source)
                    .iter()
                    .any(|row| row.target == target)
            })
    }
    pub(crate) fn navigate_relationship(&mut self, target: RelationshipTarget) -> Vec<Effect> {
        if !self.valid_relationship(target.clone()) {
            return vec![Effect::Redraw];
        }
        self.read_member_in_graph(target.graph, target.member)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use kernel::graph::RelationTerm;
    use kernel::workspace::ids as workspace_ids;
    use mere::profile::core::ids as core_ids;

    fn setup() -> (App, GraphId, uuid::Uuid, uuid::Uuid) {
        let mut app = App::test_stub();
        app.update(Action::OpenAddress("https://example.test/a".into()));
        let pane = app.default_graph_pane();
        let a = app.graph_pane_focused_member(pane).unwrap();
        let b = app
            .with_graph_pane(pane, |canvas| {
                canvas.open_member_as_new_node(None, "https://example.test/b")
            })
            .unwrap();
        app.with_graph_pane(pane, |canvas| {
            canvas.ingest_graph(|graph| {
                let ak = graph.get_node_by_id(a).unwrap().0;
                let bk = graph.get_node_by_id(b).unwrap().0;
                for (from, to, kind) in [
                    (ak, bk, core_ids::REL_HYPERLINK),
                    (ak, bk, core_ids::REL_CITES),
                    (bk, ak, core_ids::REL_QUOTES),
                ] {
                    kernel::graph::apply::assert_relation(graph, from, to, RelationClaim::of(kind))
                        .unwrap();
                }
                true
            });
        });
        let graph = app.graph_for_pane(pane).unwrap();
        (app, graph, a, b)
    }

    #[test]
    fn relationship_edit_targets_both_same_address_members_in_the_focused_graph() {
        let (mut app, id, frame, first) = setup();
        let second = Uuid::new_v4();
        app.graph_runtimes
            .canvas_mut(id)
            .unwrap()
            .ingest_graph(|graph| {
                kernel::graph::apply::add_node(
                    graph,
                    Some(second),
                    "https://example.test/b".into(),
                    kernel::geometry::PortablePoint::new(0.0, 0.0),
                );
                true
            });
        app.update(Action::RevealGraphMember(frame));
        let source = app.relationship_source(id, frame).unwrap();
        let predicate = workspace_ids::REL_ARRANGEMENT_FRAME_MEMBER;
        let wrong_graph = GraphId::from_uuid(Uuid::new_v4());
        let clone = app.graph_runtimes.canvas(id).unwrap().graph().clone();
        app.graph_runtimes.activate_or_insert(
            wrong_graph,
            None,
            cartography::canvas::Canvas::with_graph(clone),
        );
        app.graph_runtimes.activate(id);
        let wrong = app.relationship_source(wrong_graph, frame).unwrap();
        for (source, member, predicate) in [
            (wrong, first, predicate),
            (source, Uuid::new_v4(), predicate),
            (source, first, workspace_ids::REL_TRAVERSAL),
        ] {
            assert!(
                !app.update(Action::EditRelationship(RelationshipEdit::Add {
                    source,
                    member,
                    predicate
                }))
                .contains(&Effect::SaveSession)
            );
        }
        for member in [first, second] {
            assert!(
                app.update(Action::EditRelationship(RelationshipEdit::Add {
                    source,
                    member,
                    predicate
                }))
                .contains(&Effect::SaveSession)
            );
        }
        let current = app.graph_runtimes.canvas(id).unwrap().graph();
        assert_eq!(
            current.get_node_by_id(first).unwrap().1.url(),
            current.get_node_by_id(second).unwrap().1.url()
        );
        let members: std::collections::HashSet<_> = current
            .arrangement_edges()
            .filter(|edge| {
                edge.predicate == predicate && current.get_node(edge.from).unwrap().id == frame
            })
            .map(|edge| current.get_node(edge.to).unwrap().id)
            .collect();
        assert_eq!(members, std::collections::HashSet::from([first, second]));
        assert_eq!(
            app.graph_runtimes
                .canvas(wrong_graph)
                .unwrap()
                .graph()
                .arrangement_edges()
                .count(),
            0
        );
    }

    #[test]
    fn changing_and_removing_an_assertion_keeps_other_claims_on_the_pair() {
        let (mut app, id, from, to) = setup();
        app.update(Action::RevealGraphMember(from));
        let source = app.relationship_source(id, from).unwrap();
        let mut protected_id = None;
        app.graph_runtimes
            .canvas_mut(id)
            .unwrap()
            .ingest_graph(|graph| {
                let from = graph.get_node_key_by_id(from).unwrap();
                let to = graph.get_node_key_by_id(to).unwrap();
                let (_, assertion) = graph
                    .try_assert_relation_statement(
                        from,
                        to,
                        SemanticStatementSpec {
                            predicate: workspace::iri(core_ids::REL_CITES).into(),
                            label: None,
                            basis: Default::default(),
                            graph_scope: mere::model::GraphScope::Default,
                            provenance_iri: Some("urn:asserter:another-writer".into()),
                            asserted_at_ms: None,
                        },
                    )
                    .unwrap();
                protected_id = Some(assertion.statement_id);
                true
            });
        let protected_id = protected_id.unwrap();
        let [cites] = app
            .editable_relationship_assertions(source)
            .into_iter()
            .filter(|assertion| assertion.predicate == core_ids::REL_CITES)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap_or_else(|_| panic!("expected one authored citation"));
        let changed = workspace_ids::REL_ARRANGEMENT_FRAME_MEMBER;
        assert!(
            app.update(Action::EditRelationship(RelationshipEdit::Change {
                source,
                assertion: cites.clone(),
                predicate: changed,
            }))
            .contains(&Effect::SaveSession)
        );
        assert!(
            !app.update(Action::EditRelationship(RelationshipEdit::Remove {
                source,
                assertion: cites,
            }))
            .contains(&Effect::SaveSession)
        );
        let assertion = app
            .editable_relationship_assertions(source)
            .into_iter()
            .find(|assertion| assertion.predicate == changed && assertion.member == to)
            .unwrap();
        assert!(
            app.update(Action::EditRelationship(RelationshipEdit::Remove {
                source,
                assertion
            }))
            .contains(&Effect::SaveSession)
        );
        let graph = app.graph_runtimes.canvas(id).unwrap().graph();
        let rows = relationships(id, graph, from);
        assert_eq!(rows.len(), 3);
        assert!(graph.find_held_assertion(&protected_id).is_some());
        assert!(
            rows.iter()
                .any(|row| row.target.kind.id() == Some(core_ids::REL_HYPERLINK))
        );
        assert!(
            rows.iter()
                .any(|row| row.target.kind.id() == Some(core_ids::REL_QUOTES))
        );
    }

    #[test]
    fn same_neighbor_preserves_each_predicate_and_direction_without_mutating_truth() {
        let (app, id, a, b) = setup();
        let graph = app.graph_runtimes.canvas(id).unwrap().graph();
        let count = graph.projected_relations().count();
        let rows = relationships(id, graph, a);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.target.member == b));
        for label in ["Links to", "Cites", "Quoted by"] {
            assert!(rows.iter().any(|r| r.relationship == label));
        }
        let reverse = relationships(id, graph, b);
        for label in ["Linked from", "Cited by", "Quotes"] {
            assert!(reverse.iter().any(|r| r.relationship == label));
        }
        assert_eq!(graph.projected_relations().count(), count);
        assert_eq!(graph.nodes().count(), 2);
    }

    #[test]
    fn relationship_target_keeps_its_graph_when_member_ids_exist_in_two_graphs() {
        use crate::panes::{PaneContent, PaneId, PaneNode, SplitAxis};
        let (mut app, first, a, _) = setup();
        let second = GraphId::from_uuid(uuid::Uuid::new_v4());
        let mut clone = cartography::canvas::Canvas::new();
        clone.set_graph(app.graph_runtimes.canvas(first).unwrap().graph().clone());
        app.graph_runtimes.activate_or_insert(second, None, clone);
        app.frisket.root = PaneNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: Box::new(PaneNode::Leaf {
                pane_id: PaneId(0),
                content: PaneContent::Orrery,
                graph_id: first,
            }),
            second: Box::new(PaneNode::Leaf {
                pane_id: PaneId(100),
                content: PaneContent::Orrery,
                graph_id: second,
            }),
        };
        app.index_pane_spaces();
        for graph in [first, second] {
            let row = relationships(graph, app.graph_runtimes.canvas(graph).unwrap().graph(), a)[0]
                .clone();
            app.update(Action::NavigateRelationship(row.target.clone()));
            let owner = app.active_pane.unwrap();
            assert_eq!(app.graph_for_pane(owner), Some(graph));
            assert!(
                app.workbench_for_pane(owner)
                    .unwrap()
                    .has_tile(row.target.member)
            );
        }
    }

    #[test]
    fn relationship_navigation_reuses_member_and_refuses_wrong_graph_or_predicate() {
        let (mut app, id, a, b) = setup();
        let row = relationships(id, app.graph_runtimes.canvas(id).unwrap().graph(), a)[0].clone();
        let mut wrong = row.target.clone();
        wrong.graph = GraphId::nil();
        assert!(
            !app.update(Action::NavigateRelationship(wrong))
                .contains(&Effect::SaveSession)
        );
        let mut wrong = row.target.clone();
        wrong.kind = RelationTerm::of(core_ids::REL_BLOCKS);
        assert!(
            !app.update(Action::NavigateRelationship(wrong))
                .contains(&Effect::SaveSession)
        );
        app.update(Action::NavigateRelationship(row.target.clone()));
        assert!(app.active_workbench().unwrap().has_tile(b));
        assert_eq!(
            app.graph_runtimes
                .canvas(id)
                .unwrap()
                .graph()
                .nodes()
                .count(),
            2
        );
    }
}
