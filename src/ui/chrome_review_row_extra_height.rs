use super::*;

pub(crate) fn chrome_review_row_extra_height(
    text: &str,
    appearance: &crate::shell_services::AppearanceConfig,
) -> f32 {
    let (review_height, _) = chrome_card_row_metrics(text, true, appearance);
    let (ordinary_height, _) = ordinary_chrome_row_metrics(appearance.ui_zoom);
    (review_height - ordinary_height).max(0.0)
}
