use super::*;

pub(crate) fn add_address(graph: &mut Graph, id: Uuid, address: &str, title: &str) -> NodeKey {
    let key = add_node(
        graph,
        Some(id),
        address.to_string(),
        PortablePoint::new(0.0, 0.0),
    );
    if !title.trim().is_empty() {
        apply_graph_delta(
            graph,
            GraphDelta::SetNodeTitle {
                key,
                title: title.trim().to_string(),
            },
        );
    }
    key
}
