use super::*;

pub(super) fn touched_surface_ids(graph: &Graph, delta: &CapturedDelta) -> Vec<String> {
    use CapturedDelta as D;
    use mere::model::resource::TAGGED_WITH_IRI;

    let mut resources = HashSet::new();
    match delta {
        D::ReplaySetResourceRecordById { resource_id, .. } => {
            if let Ok(id) = resource_id.parse::<uuid::Uuid>() {
                resources.insert(id);
                for (from, to, payload) in graph.resource_edges() {
                    if to.id() == id
                        && payload
                            .semantic_statements()
                            .iter()
                            .any(|statement| statement.predicate == TAGGED_WITH_IRI)
                    {
                        resources.insert(from.id());
                    }
                }
            }
        },
        D::ReplaySetResourceEdgesByIds {
            from_resource_id,
            to_resource_id,
            ..
        } => {
            for id in [from_resource_id, to_resource_id] {
                if let Ok(id) = id.parse::<uuid::Uuid>() {
                    resources.insert(id);
                }
            }
        },
        _ => {},
    }
    let mut surfaces: Vec<String> = touched_ids(delta)
        .into_iter()
        .map(str::to_owned)
        .chain(resources.into_iter().flat_map(|id| {
            graph
                .surface_ids_showing_resource(id)
                .into_iter()
                .map(|id| id.to_string())
        }))
        .collect();
    surfaces.sort_unstable();
    surfaces.dedup();
    surfaces
}
