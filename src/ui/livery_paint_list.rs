use super::*;

pub(super) fn livery_paint_list(dom: &ScriptedDom, sheet: &str, w: u32, h: u32) -> LiveryPaintList {
    let dom = &cambium_rootstock::WindowDom::document(dom);
    let mut snapshot = LiverySnapshot::new(dom, sheet, (w, h));
    paint_snapshot(dom, &mut snapshot, w, h, &HashMap::new(), (0.0, 0.0))
}
