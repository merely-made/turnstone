use super::*;

pub(crate) fn hit_test(
    dom: &ScriptedDom,
    sheet: &str,
    w: u32,
    h: u32,
    x: f32,
    y: f32,
) -> Option<DomNodeId> {
    let dom = &cambium_rootstock::WindowDom::document(dom);
    let snapshot = LiverySnapshot::new(dom, sheet, (w, h));
    snapshot_hit_test(dom, &snapshot, x, y, &HashMap::new(), (0.0, 0.0), (w, h))
}
