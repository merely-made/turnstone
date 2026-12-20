use super::*;

pub fn page_zoom_percent(scale: Option<f32>) -> u32 {
    (scale.unwrap_or(PAGE_ZOOM_DEFAULT).max(0.0) * 100.0).round() as u32
}
