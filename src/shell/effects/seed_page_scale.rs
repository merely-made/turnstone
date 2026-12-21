pub(super) fn seed_page_scale(app: &crate::app::App, node: uuid::Uuid) -> Option<f32> {
    let scale = match app.content.live_views.get(&node) {
        Some(page) => page.scale?,
        None => app.browser.get(node).and_then(|state| state.page_scale)?,
    };
    ((scale - crate::app::PAGE_ZOOM_DEFAULT).abs() >= f32::EPSILON).then_some(scale)
}
