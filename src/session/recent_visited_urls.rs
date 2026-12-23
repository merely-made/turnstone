use super::*;
use std::cmp::Reverse;

pub(crate) fn recent_visited_urls(graph: &Graph, limit: usize) -> Vec<String> {
    let visited = graph
        .nodes()
        .filter_map(|(key, node)| Some((Reverse(graph.node_last_visited(key)?), node.id, key)))
        .collect();
    first_in_order(visited, limit)
        .into_iter()
        .filter_map(|(_, _, key)| graph.get_node(key))
        .map(|node| node.url().to_owned())
        .collect()
}

pub(crate) fn first_in_order<T: Ord>(mut items: Vec<T>, limit: usize) -> Vec<T> {
    if limit < items.len() {
        items.select_nth_unstable(limit);
        items.truncate(limit);
    }
    items.sort_unstable();
    items
}
