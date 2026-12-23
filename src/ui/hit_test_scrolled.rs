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
    let dom = &cambium_rootstock::WindowDom::document(dom);
    let snapshot = LiverySnapshot::new(dom, sheet, (w, h));
    let offset = clamp_scroll(scroll.offset, snapshot.content_extent(), (w, h));
    snapshot_hit_test(dom, &snapshot, x, y, &HashMap::new(), offset, (w, h))
}
