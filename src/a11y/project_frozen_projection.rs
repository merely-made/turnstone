use super::*;
use uxtree::frozen::FrozenUxTree;

pub(super) fn project_frozen_projection(app: &App) -> UxTree {
    let graph = app.graph_runtimes.graph();
    let scene = crate::remote_projection::disclose_scene(
        graph,
        app.graph_runtimes.focused_key(),
        (248.0, 168.0),
        sceno::Spiral::default(),
    );
    let names = graph
        .nodes()
        .map(|(key, node)| {
            (
                sceno::SourceRef::new(cartography::MERE_GRAPH_ADAPTER, node.id.to_string()),
                graph.node_display_label(key),
            )
        })
        .collect();
    graphshell_client::frozen::FrozenScene::freeze(&scene, "Disclosed projection", &names)
        .to_ux_tree("turnstone/frozen-projection")
}
