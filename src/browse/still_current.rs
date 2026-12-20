use super::*;

pub(crate) fn still_current(canvas: &Canvas, node: Uuid, url: &str) -> bool {
    canvas
        .graph()
        .get_node_by_id(node)
        .is_some_and(|(_, n)| n.url() == url)
}
