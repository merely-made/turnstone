use std::collections::BTreeSet;

use cartography::canvas::Canvas;
use kernel::graph::apply::{GraphDelta, GraphDeltaResult, apply_graph_delta};
use kernel::graph::node_facets::SEMANTIC_PROPERTIES;
use kernel::graph::{Graph, NodeFacetStore};
use periplus::FacetId;

pub(crate) fn edit_canvas_facets<R>(
    canvas: &mut Canvas,
    edit: impl FnOnce(&mut NodeFacetStore) -> R,
) -> Result<R, String> {
    let mut result = None;
    canvas.ingest_graph(|graph| {
        let edited = edit_facets(graph, edit);
        let changed = matches!(edited, Ok((_, true)));
        result = Some(edited.map(|(answer, _)| answer));
        changed
    });
    result.unwrap_or_else(|| Err("canvas facet edit did not run".into()))
}

pub(crate) fn try_edit_canvas_facets<R, E>(
    canvas: &mut Canvas,
    edit: impl FnOnce(&mut NodeFacetStore) -> Result<R, E>,
) -> Result<Result<R, E>, String> {
    let mut after = canvas.graph().facets().clone();
    match edit(&mut after) {
        Ok(answer) => edit_canvas_facets(canvas, |facets| *facets = after).map(|()| Ok(answer)),
        Err(error) => Ok(Err(error)),
    }
}

pub(crate) fn edit_graph_facets<R>(
    graph: &mut Graph,
    edit: impl FnOnce(&mut NodeFacetStore) -> R,
) -> Result<R, String> {
    edit_facets(graph, edit).map(|(answer, _)| answer)
}

fn edit_facets<R>(
    graph: &mut Graph,
    edit: impl FnOnce(&mut NodeFacetStore) -> R,
) -> Result<(R, bool), String> {
    let mut after = graph.facets().clone();
    let answer = edit(&mut after);
    let edits = Edits::between(graph, &after);
    if !edits.changed {
        return Ok((answer, false));
    }
    if edits.restates_properties {
        let mut trial = graph.clone();
        trial.set_recorder(None);
        edits.clone().apply(&mut trial, after.clone())?;
    }
    edits.apply(graph, after)?;
    Ok((answer, true))
}

#[derive(Clone, Default)]
struct Edits {
    deltas: Vec<GraphDelta>,
    changed: bool,
    beyond_pages: bool,
    restates_properties: bool,
}

impl Edits {
    fn between(graph: &Graph, after: &NodeFacetStore) -> Self {
        let before = graph.facets();
        let properties = FacetId::new(SEMANTIC_PROPERTIES);
        let mut edits = Self::default();
        for id in after.unshared_nodes(before) {
            let (old, new) = (before.facets_of(id), after.facets_of(id));
            if old == new {
                continue;
            }
            edits.changed = true;
            let differs = |name: &FacetId| {
                old.and_then(|facets| facets.get(name)) != new.and_then(|facets| facets.get(name))
            };
            edits.restates_properties |= differs(&properties);
            if graph.get_node_by_id(*id).is_none() {
                edits.beyond_pages = true;
                continue;
            }
            let names: BTreeSet<&FacetId> = [old, new]
                .into_iter()
                .flatten()
                .flat_map(|facets| facets.iter().map(|(name, _)| name))
                .filter(|name| differs(name))
                .collect();
            edits.deltas.extend(names.into_iter().map(|name| {
                let (node_id, facet) = (*id, name.as_str().to_owned());
                match new.and_then(|facets| facets.get(name)) {
                    Some(value) => GraphDelta::ReplaySetNodeFacetById {
                        node_id,
                        facet,
                        value: value.clone(),
                    },
                    None => GraphDelta::ReplayRemoveNodeFacetById { node_id, facet },
                }
            }));
        }
        edits
    }

    fn apply(self, graph: &mut Graph, after: NodeFacetStore) -> Result<(), String> {
        for delta in self.deltas {
            if let GraphDeltaResult::Refused(reason) = apply_graph_delta(graph, delta) {
                return Err(format!("graph refused facet edit: {reason:?}"));
            }
        }
        if self.beyond_pages || self.restates_properties {
            graph
                .install_facets(after)
                .map_err(|error| format!("graph refused facet store: {error}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::graph::apply::{GraphDelta, apply_graph_delta};
    use uuid::Uuid;

    #[test]
    fn detached_facet_edits_replay_through_the_graph_recorder() {
        let mut graph = Graph::new();
        let id = Uuid::new_v4();
        apply_graph_delta(
            &mut graph,
            GraphDelta::AddNode {
                id: Some(id),
                url: "turnstone://facet-edit".into(),
                position: Default::default(),
            },
        );
        let mut canvas = Canvas::new();
        canvas.set_graph(graph);
        let result = edit_canvas_facets(&mut canvas, |facets| {
            facets.set(
                id,
                FacetId::new("test.owner"),
                serde_json::json!("value"),
                &periplus::AcceptAll,
            )
        })
        .unwrap();
        assert!(result.is_ok());
        let graph = canvas.graph();
        assert_eq!(
            graph.facets().get(&id, &FacetId::new("test.owner")),
            Some(&serde_json::json!("value"))
        );
    }
}
