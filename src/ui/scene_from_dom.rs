use super::*;

pub fn scene_from_dom(dom: &ScriptedDom, sheet: &str, w: u32, h: u32) -> netrender::Scene {
    let dom = &cambium_rootstock::WindowDom::document(dom);
    let mut snapshot = LiverySnapshot::new(dom, sheet, (w, h));
    let viewport = DeviceIntSize::new(w as i32, h as i32);
    let plist = paint_snapshot(dom, &mut snapshot, w, h, &HashMap::new(), (0.0, 0.0));
    composite(viewport, &plist)
}
