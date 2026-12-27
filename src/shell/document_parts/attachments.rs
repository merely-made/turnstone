//! Save requests are coalesced. A queued save (or the completion of an
//! earlier one) is not evidence of an attached clip. Only acknowledge a
//! journal row after the snapshot containing its exact edge is durable.
use super::*;
use crate::shell::session_saves::Save;
use eidetic::ManifestId;
use kernel::graph::Graph;
use mere::profile::core::ids;

pub(super) struct Attachment {
    pane: PaneId,
    graph: GraphId,
    runtime: Uuid,
    source: Uuid,
    resource: String,
    id: ManifestId,
    claim: custody::Claim,
    writing: bool,
}

fn includes(graph: &Graph, source: Uuid, resource: &str, clip: &str) -> bool {
    let Some((parent, node)) = graph.get_node_by_id(source) else {
        return false;
    };
    let Some((child, _)) = graph.get_node_by_url(clip) else {
        return false;
    };
    let rel = mere::model::RelationSelector::predicate(mere::profile::core::iri(
        ids::REL_PROVENANCE_CLIPPED_FROM,
    ));
    node.url() == resource
        && graph
            .projected_relations_between(child, parent)
            .any(|(_, r)| r.has_relation(&rel))
}

impl Shell {
    pub(super) fn queue_part_attachment(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        source: Uuid,
        id: ManifestId,
    ) -> Result<(), String> {
        if self.app.graph_snapshot_save_effect(graph).is_none() {
            return Err("This Map cannot be saved".into());
        }
        let runtime = self
            .app
            .graph_runtimes
            .get(graph)
            .ok_or("Map closed")?
            .instance;
        let claim = self.part_claim()?;
        self.part_work
            .attachments
            .retain(|p| p.writing || p.graph != graph || p.id != id);
        let resource = self.member_address(graph, source)?;
        self.part_work.attachments.push(Attachment {
            pane,
            graph,
            runtime,
            source,
            resource,
            id,
            claim,
            writing: false,
        });
        Ok(())
    }

    pub(in crate::shell) fn stage_part_attachments(
        &mut self,
        save: Save,
        snapshot: Option<&Graph>,
    ) {
        if self.part_work.attachments.is_empty() {
            return;
        }
        let graph = match save {
            Save::Session => self.app.graph_runtimes.active_graph(),
            Save::Snapshot { graph, .. } => graph,
            Save::Scene(_) => return,
        };
        let mut queued = std::mem::take(&mut self.part_work.attachments);
        queued.retain_mut(|entry| {
            if !entry.claim.valid(self)
                || self.app.graph_runtimes.get(entry.graph).map(|r| r.instance)
                    != Some(entry.runtime)
            {
                return false;
            }
            if entry.graph != graph {
                return true;
            }
            entry.writing = snapshot.is_some_and(|g| {
                includes(
                    g,
                    entry.source,
                    &entry.resource,
                    &crate::retained_clip::address(entry.id),
                )
            });
            if !entry.writing && self.app.graph_for_pane(entry.pane) == Some(graph) {
                self.part_status(
                    entry.pane,
                    "Kept privately · graph attachment not saved · retry with Clips here",
                );
            }
            entry.writing
        });
        self.part_work.attachments = queued;
    }

    pub(in crate::shell) fn finish_part_attachments(&mut self, written: bool) {
        let pending = std::mem::take(&mut self.part_work.attachments);
        for entry in pending {
            if !entry.claim.valid(self) {
                continue;
            }
            if !entry.writing {
                self.part_work.attachments.push(entry);
                continue;
            }
            let pane = entry.pane;
            let graph = entry.graph;
            let result = (|| {
                if !written {
                    return Err("Graph write failed".to_string());
                }
                self.clip_owner.parts_attached(
                    entry.claim.access(),
                    entry.claim.epoch,
                    entry.id,
                    graph.as_uuid().to_string(),
                    self.app.research.storage_limits()?,
                )
            })();
            match result {
                Ok(task) => self.wait_parts(entry.claim, task, move |s, v| {
                    if let Err(e) = v.and_then(|v| v)
                        && s.app.graph_for_pane(pane) == Some(graph)
                    {
                        s.part_status(
                            pane,
                            format!("Attached · retry journal with Clips here: {e}"),
                        )
                    }
                }),
                Err(e) if self.app.graph_for_pane(pane) == Some(graph) => {
                    self.part_status(
                        pane,
                        format!("Kept privately · {e} · retry with Clips here"),
                    );
                },
                Err(_) => (),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::graph::{RelationClaim, apply};

    #[test]
    fn only_the_saved_clip_to_source_edge_can_acknowledge_the_journal() {
        let mut graph = Graph::new();
        let source = Uuid::new_v4();
        let resource = "https://example.invalid/original";
        let clip = "turnstone:clip-A";
        let from = apply::add_node(
            &mut graph,
            Some(source),
            resource.into(),
            Default::default(),
        );
        let to = apply::add_node(&mut graph, None, clip.into(), Default::default());
        assert!(!includes(&graph, source, resource, clip));
        let rel = || RelationClaim::of(ids::REL_PROVENANCE_CLIPPED_FROM);
        apply::assert_relation(&mut graph, from, to, rel()).unwrap();
        assert!(!includes(&graph, source, resource, clip));
        let old = graph.clone();
        apply::assert_relation(&mut graph, to, from, rel()).unwrap();
        assert!(includes(&graph, source, resource, clip));
        assert!(!includes(&old, source, resource, clip));
        assert!(!includes(
            &graph,
            source,
            "https://example.invalid/new",
            clip
        ));
        assert!(!includes(&graph, Uuid::new_v4(), resource, clip));
        assert!(!includes(&graph, source, resource, "turnstone:clip-B"));
    }
}
