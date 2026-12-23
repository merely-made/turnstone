use super::*;

pub fn ime_cursor_area_at(state: &OmnibarState, left: f32, top: f32) -> ((f32, f32), (f32, f32)) {
    let shown = state.shown();
    let chars_before = shown.render_text()[..shown.caret_byte_in_render()]
        .chars()
        .count();
    (
        (left + 16.0 + chars_before as f32 * 8.0, top + 10.0),
        (2.0, 28.0),
    )
}
