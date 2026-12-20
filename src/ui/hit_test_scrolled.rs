use super::*;

pub fn hit_test_scrolled(
    dom: &ScriptedDom,
    sheet: &str,
    w: u32,
    h: u32,
    x: f32,
    y: f32,
    scroll: &PaneScroll,
) -> Option<DomNodeId> {
    let snapshot = build_livery_snapshot(dom, sheet, w, h, TextSystem::new());
    let offset = clamp_scroll(scroll.offset, snapshot.content_extent, (w, h));
    snapshot_hit_test(dom, &snapshot, x, y, &HashMap::new(), offset, (w, h))
}
