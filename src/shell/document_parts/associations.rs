//! Only explicit associations go into the graph. Retained payloads and their
//! private backing live under the custody worker, never on a Map node.
use super::*;
pub(super) use crate::document_parts::associations::Association;
use kernel::graph::{RelationClaim, apply};
use mere::profile::core::ids;
pub(super) fn associations(
    canvas: &cartography::canvas::Canvas,
    member: Uuid,
) -> Result<Vec<Association>, String> {
    crate::document_parts::associations::list(canvas.graph(), member)
}

fn view_key(
    pane: PaneId,
    member: Uuid,
    map: &cartography::document_map::DocumentMap,
) -> Result<String, String> {
    let wire = serde_json::to_vec(&(pane, member, map.edition())).map_err(|e| e.to_string())?;
    Ok(blake3::hash(&wire).to_hex().to_string())
}
impl Shell {
    pub(super) fn restore_part_arrangement(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        id: Uuid,
    ) -> Result<(), String> {
        let map = self
            .app
            .graph_views
            .parts
            .get(pane)
            .maps
            .get_mut(&id)
            .ok_or("Missing expansion")?;
        let key = view_key(pane, id, map)?;
        if let Some(saved) = self
            .app
            .graph_runtimes
            .get(graph)
            .and_then(|runtime| runtime.view.document_arrangements.get(&key))
        {
            map.arrangement = saved.clone();
        }
        Ok(())
    }
    pub(super) fn remember_part_arrangement(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        id: Uuid,
    ) -> Result<(), String> {
        let map = self
            .app
            .graph_views
            .parts
            .get(pane)
            .maps
            .get(&id)
            .ok_or("Missing expansion")?;
        let mut state = map.arrangement.clone();
        state.filter.clear();
        let key = view_key(pane, id, map)?;
        self.app
            .graph_runtimes
            .get_mut(graph)
            .ok_or("Map closed")?
            .view
            .document_arrangements
            .insert(key, state);
        self.app.save_scene_view(graph).map_err(|e| e.to_string())
    }
    pub(super) fn apply_association(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        job: Job,
    ) -> Result<(), String> {
        let source = match &job {
            Job::Undo(id) => *id,
            Job::Tag(t, _) | Job::Note(t, _) => self.source_for(pane, t)?,
            Job::Link(t, to) => {
                self.source_for(pane, to)?;
                self.source_for(pane, t)?
            },
            _ => return Err("Unsupported part command".into()),
        };
        let runtime = self.app.graph_runtimes.get_mut(graph).ok_or("Map closed")?;
        let facets = crate::document_parts::associations::edit(
            runtime.canvas.graph(),
            self.app.graph_views.parts.get(pane),
            source,
            job,
        )?;
        crate::graph_facets::edit_canvas_facets(&mut runtime.canvas, |store| *store = facets)?;
        self.save_part_graph(graph);
        self.review_associations(pane, graph, source)
    }
    pub(super) fn review_associations(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        source: Uuid,
    ) -> Result<(), String> {
        let runtime = self.app.graph_runtimes.get(graph).ok_or("Map closed")?;
        let list = associations(&runtime.canvas, source)?;
        self.part_work.references.remove(&(pane, source));
        let links = list
            .iter()
            .filter_map(|a| Some((a.subject.clone(), a.object.clone()?)))
            .collect();
        self.app
            .graph_views
            .parts
            .get(pane)
            .crossing
            .insert(source, links);
        if let Some(a) = list.last() {
            let to = a
                .object
                .as_ref()
                .map(|o| format!(" → {} / {}", o.edition.resource, o.part))
                .unwrap_or_else(|| a.value.clone());
            self.part_status(
                pane,
                format!(
                    "{} associations · Reference only · {} {} {}{}",
                    list.len(),
                    a.subject.part,
                    a.kind,
                    to,
                    if a.subject.inclusion.is_empty() {
                        ""
                    } else {
                        " · this use"
                    }
                ),
            )
        }
        Ok(())
    }
    fn save_part_graph(&mut self, graph: GraphId) {
        let mut effects = vec![crate::action::Effect::SaveSession];
        effects.extend(self.app.graph_snapshot_save_effect(graph));
        self.run_effects(effects)
    }
    pub(super) fn attach_part_clip(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        source: Uuid,
        id: eidetic::ManifestId,
    ) -> Result<(), String> {
        let address = crate::retained_clip::address(id);
        let runtime = self.app.graph_runtimes.get_mut(graph).ok_or("Map closed")?;
        let mut attached = false;
        runtime.canvas.ingest_graph(|g| {
            let Some(parent) = g.get_node_key_by_id(source) else {
                return false;
            };
            let key = if let Some((key, _)) = g.get_node_by_url(&address) {
                key
            } else {
                let key = apply::add_node(g, None, address.clone(), Default::default());
                apply::apply_graph_delta(
                    g,
                    apply::GraphDelta::SetNodeTitle {
                        key,
                        title: "Clip".into(),
                    },
                );
                key
            };
            let rel = mere::model::RelationSelector::predicate(mere::profile::core::iri(
                ids::REL_PROVENANCE_CLIPPED_FROM,
            ));
            if g.projected_relations_between(key, parent)
                .any(|(_, r)| r.has_relation(&rel))
            {
                attached = true;
                return false;
            }
            attached = apply::assert_relation(
                g,
                key,
                parent,
                RelationClaim::of(ids::REL_PROVENANCE_CLIPPED_FROM),
            )
            .is_some();
            true
        });
        if !attached {
            return Err("Could not attach clip to its source".into());
        }
        self.save_part_graph(graph);
        let claim = self.part_claim()?;
        let task = self.clip_owner.parts_attached(
            claim.access(),
            claim.epoch,
            id,
            graph.as_uuid().to_string(),
            self.app.research.storage_limits()?,
        )?;
        self.wait_parts(claim, task, move |s, v| {
            if let Err(e) = v.and_then(|v| v) {
                s.part_status(pane, format!("Attached · retry journal: {e}"))
            }
        });
        Ok(())
    }
    pub(super) fn return_to_source(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        id: Uuid,
    ) -> Result<(), String> {
        let address = self.member_address(graph, id)?;
        let claim = self.part_claim()?;
        let task = self.clip_owner.read_parts_index(
            claim.access(),
            claim.epoch,
            self.app.research.storage_limits()?,
        )?;
        self.wait_parts(claim, task, move |s, v| {
            let result = (|| -> Result<String, String> {
                let index = v??;
                if s.app.graph_for_pane(pane) != Some(graph)
                    || s.member_address(graph, id)? != address
                {
                    return Err("Map changed".into());
                }
                if let Some(crate::retained_clip::ClipRequest::Read(clip)) =
                    crate::retained_clip::request(&address)?
                {
                    let t = index
                        .show_in_source(clip, s.active_clip_member(pane, clip))
                        .ok_or("Source reference unavailable")?;
                    let t = &sets::return_target(t.clone());
                    let source = s
                        .app
                        .graph_runtimes
                        .get(graph)
                        .and_then(|r| r.canvas.graph().get_node_by_url(&t.edition.resource))
                        .map(|(_, n)| n.id)
                        .ok_or("Reference only · original source not on this Map")?;
                    let reading =
                        s.document_reading(graph, source, t.edition.representation == "observed")?;
                    if !reading.contains(t) {
                        return Err(format!(
                            "Reference only · {} / {}",
                            t.edition.resource, t.part
                        ));
                    }
                    s.app.graph_views.parts.get(pane).install(source, reading)?;
                    s.app.graph_views.parts.get(pane).reveal(source, t)?;
                    return Ok(format!("Source · {} / {}", t.edition.resource, t.part));
                }
                let entries = index.clips_from_here(&address);
                let current = graph.as_uuid().to_string();
                let matching = entries
                    .into_iter()
                    .filter(|e| e.graph == current)
                    .collect::<Vec<_>>();
                for entry in &matching {
                    if !entry.attached
                        && let Some((_, t)) = entry.members.first()
                        && s.source_for(pane, t) == Ok(id)
                    {
                        s.attach_part_clip(pane, graph, id, entry.id)?;
                    }
                }
                if let Some(entry) = matching.last() {
                    let url = crate::retained_clip::address(entry.id);
                    if let Some((_, node)) = s
                        .app
                        .graph_runtimes
                        .get(graph)
                        .and_then(|r| r.canvas.graph().get_node_by_url(&url))
                    {
                        s.app.graph_pane_select_member(pane, node.id);
                    }
                }
                Ok(format!(
                    "{} clips from here · {} sets",
                    matching.len(),
                    index.sets().len()
                ))
            })();
            s.part_status(pane, result.unwrap_or_else(|e| e));
        });
        Ok(())
    }
}
