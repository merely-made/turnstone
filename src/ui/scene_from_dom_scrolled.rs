use super::*;

pub fn scene_from_dom_scrolled(
    dom: &ScriptedDom,
    sheet: &str,
    w: u32,
    h: u32,
    scroll: &mut PaneScroll,
) -> netrender::Scene {
    let dom = &cambium_rootstock::WindowDom::document(dom);
    let mut snapshot = LiverySnapshot::new(dom, sheet, (w, h));
    scroll.offset = clamp_scroll(scroll.offset, snapshot.content_extent(), (w, h));
    let viewport = DeviceIntSize::new(w as i32, h as i32);
    let mut plist = paint_snapshot(dom, &mut snapshot, w, h, &HashMap::new(), scroll.offset);
    append_scrollbars(
        &mut plist,
        snapshot.content_extent(),
        (w, h),
        scroll.offset,
        scroll.alpha(),
    );
    composite(viewport, &plist)
}
