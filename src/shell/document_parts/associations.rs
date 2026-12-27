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
        let mut result = Err("Map edit did not run".to_string());
        runtime.canvas.ingest_graph(|graph| {
            result = facets.apply(graph);
            result.is_ok()
        });
        result?;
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
        self.app.graph_views.parts.get(pane).show_associations(source,&list);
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
    pub(super) fn save_part_graph(&mut self, graph: GraphId) {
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
        self.queue_part_attachment(pane, graph, source, id)?;
        self.save_part_graph(graph);
        Ok(())
    }
    pub(super) fn show_contributed_source(
        &mut self,
        request: &crate::document_parts::associations::ReturnRequest,
    ) -> Result<String, String> {
        self.part_claim()?;
        let pane = self.app.primary_graph_for_navigation(None).ok_or("Open your personal Map")?;
        let graph = self.app.graph_for_pane(pane).ok_or("No personal Map")?;
        let runtime = self.app.graph_runtimes.get(graph).ok_or("Map closed")?;
        let t = request.original(runtime.canvas.graph())?;
        let (source, status) = self.reveal_private_source(pane, graph, &t)?;
        self.app.reveal_pane(pane);
        self.app.graph_pane_select_member(pane, source);
        self.part_status(pane, status);
        self.request_redraw();
        Ok("Shown on your private Map".to_string())
    }

    fn reveal_private_source(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        t: &Target,
    ) -> Result<(Uuid, String), String> {
        let source = self.app.graph_runtimes.get(graph)
            .and_then(|r| r.canvas.graph().get_node_by_url(&t.edition.resource))
            .map(|(_, n)| n.id)
            .ok_or("Reference only · original source not on this Map")?;
        if let Some(crate::retained_clip::ClipRequest::Read(id)) =
            crate::retained_clip::request(&t.edition.resource)?
        {
            self.reopen_part_clip(pane, graph, source, id, Some(t.clone()))?;
            return Ok((source, "Opening original retained member".into()));
        }
        let reading = self.document_reading(graph, source, t.edition.representation == "observed")?;
        if !reading.contains(t) {
            return Err(format!("Reference only · {} / {}", t.edition.resource, t.part));
        }
        let view = self.app.graph_views.parts.get(pane);
        view.install(source, reading)?;
        view.reveal(source, t)?;
        let label = crate::document_parts::guest_target::describe(t);
        Ok((source, format!("Source · {} / {label}", t.edition.resource)))
    }

    pub(super) fn return_to_source(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        id: Uuid,
        descendants: bool,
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
                if !descendants && let Some(crate::retained_clip::ClipRequest::Read(clip)) =
                    crate::retained_clip::request(&address)?
                {
                    let selected = s.app.graph_views.parts.get(pane).maps.get(&id)
                        .and_then(|map| map.selected.last())
                        .filter(|t| t.edition.resource == address)
                        .map(|t| t.part.clone());
                    let member = selected.as_deref().unwrap_or_else(|| s.active_clip_member(pane, clip));
                    let t = index
                        .show_in_source(clip, member)
                        .ok_or("Source reference unavailable")?;
                    let t = &sets::return_target(t.clone());
                    return s.reveal_private_source(pane, graph, t).map(|(_,status)|status);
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
                        && s.source_for(pane, &sets::return_target(t.clone())) == Ok(id)
                    {
                        s.attach_part_clip(pane, graph, id, entry.id)?;
                    }
                }
                let runtime = s.app.graph_runtimes.get(graph).ok_or("Map closed")?;
                let nodes = matching.iter().filter_map(|entry| {
                    let address = crate::retained_clip::address(entry.id);
                    runtime.canvas.graph().get_node_by_url(&address).map(|(_, n)| n.id)
                }).collect::<Vec<_>>();
                let pending = matching.len() - nodes.len();
                if nodes.is_empty() {
                    return Ok(if pending == 0 { "No clips from this source".into() }
                        else { format!("{pending} retained · original attachment unavailable") });
                }
                let position = s.app.graph_pane_focused_member(pane)
                    .and_then(|previous| nodes.iter().position(|n| *n == previous))
                    .map_or(0, |p| (p + 1) % nodes.len());
                s.app.graph_pane_select_member(pane, nodes[position]);
                Ok(format!(
                    "Clip {}/{} from here · {pending} retained off this Map",
                    position + 1, nodes.len()
                ))
            })();
            s.part_status(pane, result.unwrap_or_else(|e| e));
        });
        Ok(())
    }
}
