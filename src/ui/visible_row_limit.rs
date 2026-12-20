use super::*;

pub fn visible_row_limit(
    configured: usize,
    placement: &crate::panes::ChromePlacement,
    viewport_h: f32,
    ui_zoom: f32,
) -> usize {
    visible_row_limit_with_extra_height(configured, placement, viewport_h, ui_zoom, 0.0)
}
