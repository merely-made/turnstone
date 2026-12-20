use super::*;

pub(super) fn frame_placement(
    surface: &crate::surface::Surface,
    w: u32,
    h: u32,
) -> ExternalTexturePlacement {
    let r = surface.rect;
    let placement = ExternalTexturePlacement::new(r.dest());
    if matches!(surface.kind, SurfaceKind::FloatFrame(_)) {
        placement.with_uv([
            r.x / w.max(1) as f32,
            r.y / h.max(1) as f32,
            (r.x + r.w) / w.max(1) as f32,
            (r.y + r.h) / h.max(1) as f32,
        ])
    } else {
        placement
    }
}
