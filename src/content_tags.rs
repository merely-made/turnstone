use kernel::graph::{Graph, NodeKey};
use std::collections::HashSet;

pub(crate) fn content_tags(graph: &Graph, key: NodeKey) -> HashSet<String> {
    graph.node_content_tags(key).unwrap_or_default()
}
