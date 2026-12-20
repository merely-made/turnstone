use super::*;

pub fn page_zoom_display(requested: Option<f32>, applied: Option<f32>) -> String {
    let requested = page_zoom_percent(requested);
    match applied {
        Some(applied) => format!(
            "{requested}% (applied {}%)",
            page_zoom_percent(Some(applied))
        ),
        None => format!("{requested}%"),
    }
}
