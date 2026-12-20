use crate::product::ProductHost;
use cartography::canvas::Canvas;
use kernel::graph::Graph;
use pandect::SavedSceneV3;

pub struct OpenedCodicil {
    pub receipt: crate::product::ImportReceipt,
    pub owner: uuid::Uuid,
    pub scene: Option<SavedSceneV3>,
    pub view_error: Option<String>,
}
pub(crate) fn install_accepted_codicil(
    canvas: &mut Canvas,
    owner: &Graph,
    scene: Option<&SavedSceneV3>,
    viewport: (u32, u32),
) -> Option<String> {
    if let Some(scene) = scene {
        if let Err(error) = canvas.restore_scene(owner, scene, viewport) {
            canvas.set_graph(owner.clone());
            return Some(error);
        }
    } else {
        canvas.set_graph(owner.clone());
    }
    None
}
pub fn open_codicil<B: muniment::Backend + Clone>(
    host: &mut graphshell_host::mere_host::MereHost<B>,
    canvas: &mut Canvas,
    bytes: &[u8],
    viewport: (u32, u32),
) -> Result<OpenedCodicil, String> {
    let (receipt, scene) = host
        .replace_with_product_codicil(bytes)
        .map_err(|e| e.to_string())?;
    let owner = host.graph_session().id().0;
    let view_error = install_accepted_codicil(canvas, host.graph(), scene.as_ref(), viewport);
    canvas.set_withdraw_policy(Some(crate::promoted_links::withdraw_policy(
        host.selected_persona(),
    )));
    Ok(OpenedCodicil {
        receipt,
        owner,
        scene,
        view_error,
    })
}

pub fn adopt_host_graph<B: muniment::Backend + Clone>(
    canvas: &mut Canvas,
    previous_owner: Option<uuid::Uuid>,
    actual_owner: uuid::Uuid,
    host: &graphshell_host::mere_host::MereHost<B>,
) {
    canvas.set_withdraw_policy(Some(crate::promoted_links::withdraw_policy(
        host.selected_persona(),
    )));
    reconcile_completed_graph(canvas, previous_owner, actual_owner, host.graph());
}

pub fn reconcile_completed_graph(
    canvas: &mut Canvas,
    previous_owner: Option<uuid::Uuid>,
    actual_owner: uuid::Uuid,
    graph: &Graph,
) {
    let keys_match = previous_owner == Some(actual_owner)
        && canvas.graph().nodes().all(|(key, node)| {
            graph
                .get_node_by_id(node.id)
                .is_none_or(|(next, _)| next == key)
                && graph.get_node(key).is_none_or(|next| next.id == node.id)
        });
    if !keys_match {
        canvas.set_graph(graph.clone());
    } else if canvas.refresh_same_topology_graph(graph).is_err() {
        canvas.ingest_graph(|current| {
            *current = graph.clone();
            true
        });
    }
}
