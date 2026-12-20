use super::*;

pub(super) fn livery_paint_list(dom: &ScriptedDom, sheet: &str, w: u32, h: u32) -> LiveryPaintList {
    let mut snapshot = build_livery_snapshot(dom, sheet, w, h, TextSystem::new());
    paint_snapshot(dom, &mut snapshot, w, h, &HashMap::new(), (0.0, 0.0))
}
