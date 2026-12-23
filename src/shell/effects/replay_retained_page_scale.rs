use super::*;

pub(in super::super) fn replay_retained_page_scale(
    app: &mut crate::app::App,
    node: uuid::Uuid,
    session: &mut dyn inker::DocumentSession<netrender::Scene>,
) {
    let Some(scale) = seed_page_scale(app, node) else {
        return;
    };
    apply_retained_page_scale(app, node, scale, session);
}
