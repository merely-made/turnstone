use super::*;

pub fn flat_layout_refusal(data_root: &Path) -> Option<String> {
    let graph = data_root.join(session_graph_store::GRAPH_FILE);
    graph
        .exists()
        .then(|| crate::old_form::refusal(&graph, "a session outside sessions/"))
}
