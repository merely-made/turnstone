use super::*;

pub(in super::super) fn frame_body_rects(
    app: &crate::app::App,
    space: SpaceRef,
    size: (u32, u32),
) -> Option<Vec<(PaneId, Rect)>> {
    frame_body_geometry(app, space, size).map(|(docked, _)| docked)
}
