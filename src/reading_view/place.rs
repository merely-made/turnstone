pub(crate) fn past_first_screen(scroll_y: f32, window_h: f32, content_h: f32) -> bool {
    let left = content_h - window_h;
    left > 0.0 && scroll_y >= window_h.min(left / 2.0)
}

pub(crate) fn tall_enough(place_y: f32, window_h: f32, content_h: f32) -> bool {
    content_h > window_h && content_h - window_h >= place_y
}
