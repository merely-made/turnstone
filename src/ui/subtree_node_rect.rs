use super::*;

pub(crate) fn subtree_node_rect(
    dom: &ScriptedDom,
    root: DomNodeId,
    node: DomNodeId,
    sheet: &str,
    w: u32,
    h: u32,
) -> Option<(f32, f32, f32, f32)> {
    let view = cambium_rootstock::WindowDom::new(dom, root);
    let snapshot = LiverySnapshot::new(&view, sheet, (w, h));
    snapshot_node_rect(&view, &snapshot, node, &HashMap::new(), (0.0, 0.0))
}
