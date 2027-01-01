//! The second, explicitly reviewed step. The public graph gets a note
//! reference and a cites assertion, never its body or private evidence.
use super::*;
use crate::web_tree::notebook::owner::{Scope, Snapshot};
use kernel::graph::{
    RelationClaim,
    apply::{GraphDelta, add_node, apply_graph_delta},
};
use mere::profile::core;

impl SavedProduct {
    // Only a graph operation can be outstanding here. Its result channel
    // outlives the consumed Knot review; a retry cannot replay that review.
    pub(in crate::web_tree) fn pending_citation(&self) -> Option<notebook::LinkReply> {
        let PendingOperation::Citation(scope, reply) = self.pending_operation.as_ref()? else {
            return None;
        };
        (!self.saving
            && self.operation_pending
            && !self.following()
            && self.retained_scope().as_ref() == Some(scope))
        .then(|| reply.clone())
    }

    pub(in crate::web_tree) fn linked_sources(&self, note: &Snapshot) -> usize {
        let Some(app) = &self.app else { return 0 };
        let g = app.host.graph();
        let Some((from, n)) = g.get_node_by_id(note.id) else {
            return 0;
        };
        if n.url() != note.address() {
            return 0;
        }
        // write_author is installed *only* during GraphSession::edit_now.
        // On a later read, use the same selected persona the host writes as.
        let author =
            mere::model::author::Author::person(app.host.selected_persona().persona.clone())
                .asserter_iri();
        let cites = core::iri(core::ids::REL_CITES);
        note.passages
            .iter()
            .map(|p| &p.source.target.edition.resource)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|url| {
                g.get_nodes_by_url(url).into_iter().any(|to| {
                    g.retained_relations_between(from, to).any(|(_, r)| {
                        r.payload().held_semantic_statements().any(|s| {
                            s.predicate == cites && s.provenance_iri.as_deref() == Some(&author)
                        })
                    })
                })
            })
            .count()
    }

    pub(in crate::web_tree) fn citation_base(
        &self,
        scope: &Scope,
        source: Uuid,
        url: &str,
        note: &Snapshot,
    ) -> Result<u64, String> {
        self.view_only()?;
        if self.selection_locked()
            || self.retained_scope().as_ref() != Some(scope)
            || self.pending_operation.is_some()
        {
            return Err("Map owner changed or busy".into());
        }
        let g = self.app.as_ref().ok_or("Map unavailable")?.host.graph();
        if note.id == source
            || g.get_node_by_id(source).is_none_or(|(_, n)| n.url() != url)
            || g.get_node_by_id(note.id)
                .is_some_and(|(_, n)| n.url() != note.address())
            || g.get_node_by_url(&note.address())
                .is_some_and(|(_, n)| n.id != note.id)
        {
            return Err("Map endpoints changed".into());
        }
        Ok(g.revision())
    }
    pub(in crate::web_tree) fn link_note(
        &mut self,
        scope: &Scope,
        source: Uuid,
        url: &str,
        note: &Snapshot,
        base: u64,
        reply: notebook::LinkReply,
    ) -> Result<(), String> {
        if self.citation_base(scope, source, url, note)? != base {
            return Err("Map changed since review".into());
        }
        let app = self.app.as_mut().ok_or("Map unavailable")?;
        app.host
            .mutate_product_graph(|g| -> Result<(), String> {
                let to = g.get_node_key_by_id(source).ok_or("Source missing")?;
                let from = g.get_node_key_by_id(note.id).unwrap_or_else(|| {
                    add_node(g, Some(note.id), note.address(), Default::default())
                });
                let author = g.write_author().asserter_iri();
                let cites = core::iri(core::ids::REL_CITES);
                let held = |graph: &kernel::graph::Graph| {
                    graph.retained_relations_between(from, to).any(|(_, r)| {
                        r.payload().held_semantic_statements().any(|s| {
                            s.predicate == cites && s.provenance_iri.as_deref() == Some(&author)
                        })
                    })
                };
                if !held(g) {
                    apply_graph_delta(
                        g,
                        GraphDelta::AssertRelation {
                            asserter_iri: author.clone(),
                            from,
                            to,
                            relation: RelationClaim::new(cites, None),
                        },
                    );
                }
                if !held(g) {
                    return Err("Map did not confirm the citation".into());
                }
                Ok(())
            })
            .map_err(|e| e.to_string())??;
        self.pending_operation = Some(PendingOperation::Citation(scope.clone(), reply));
        self.persist_operation();
        Ok(())
    }
}
