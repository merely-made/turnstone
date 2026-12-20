pub fn focused_caption(canvas: &cartography::canvas::Canvas) -> Option<String> {
    let url = canvas.focused_url()?.to_string();
    let graph = canvas.graph();
    let (key, _) = graph.get_node_by_url(&url)?;
    Some(graph.node_display_caption(key))
}
