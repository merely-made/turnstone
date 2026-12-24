use super::*;

pub(crate) fn node_rect(
    dom: &ScriptedDom,
    node: DomNodeId,
    sheet: &str,
    w: u32,
    h: u32,
) -> Option<(f32, f32, f32, f32)> {
    let dom = &cambium_rootstock::WindowDom::document(dom);
    let snapshot = LiverySnapshot::new(dom, sheet, (w, h));
    snapshot_node_rect(dom, &snapshot, node, &HashMap::new(), (0.0, 0.0))
}
