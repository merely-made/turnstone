use super::*;

pub(super) fn replay_page_scale(
    app: &mut crate::app::App,
    node: uuid::Uuid,
    producer: &mut dyn inker::SurfaceProducer,
) {
    let Some(scale) = seed_page_scale(app, node) else {
        return;
    };
    apply_page_scale(app, node, scale, producer);
}
