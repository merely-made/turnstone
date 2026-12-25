pub(super) fn seed_page_scale(app: &crate::app::App, node: uuid::Uuid) -> Option<f32> {
    let scale = app.page_scale(node);
    ((scale - crate::app::PAGE_ZOOM_DEFAULT).abs() >= f32::EPSILON).then_some(scale)
}
