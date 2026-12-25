use super::*;

pub fn ancestry_scopes(graph: &Graph, id: &str) -> Vec<ScopePath> {
    let Ok(uuid) = id.parse::<uuid::Uuid>() else {
        return Vec::new();
    };
    let Some(key) = graph.get_node_key_by_id(uuid) else {
        return ScopePath::parse(id).into_iter().collect();
    };

    let membership =
        kernel::workspace::iri(mere::profile::core::ids::REL_CONTAINMENT_COLLECTION_MEMBER);
    let mut paths: Vec<Vec<String>> = Vec::new();
    let mut frontier: Vec<(Vec<String>, kernel::graph::NodeKey, HashSet<String>)> = {
        let mut seen = HashSet::new();
        seen.insert(id.to_string());
        vec![(vec![id.to_string()], key, seen)]
    };

    while let Some((path, at, seen)) = frontier.pop() {
        let mut containers: Vec<_> = graph
            .projected_outgoing_relations(at)
            .filter(|(_, _, payload)| {
                payload
                    .held_predicates(mere::profile::core::ids::FAMILY_CONTAINMENT)
                    .iter()
                    .any(|predicate| *predicate != membership)
            })
            .map(|(container, _, _)| container)
            .chain(incipit::collections::holders(graph, at))
            .collect();
        containers.sort_unstable_by_key(|key| graph.get_node(*key).map(|node| node.id));
        containers.dedup();
        let mut grew = false;
        for container in containers {
            let Some(node) = graph.get_node(container) else {
                continue;
            };
            let container_id = node.id.to_string();
            if seen.contains(&container_id) || path.len() >= MAX_ANCESTRY_DEPTH {
                continue;
            }
            let mut next = path.clone();
            next.push(container_id.clone());
            let mut seen = seen.clone();
            seen.insert(container_id);
            frontier.push((next, container, seen));
            grew = true;
        }
        if !grew {
            paths.push(path);
        }
    }

    paths
        .into_iter()
        .filter_map(|mut path| {
            path.reverse();
            ScopePath::parse(&path.join("/")).ok()
        })
        .collect()
}
