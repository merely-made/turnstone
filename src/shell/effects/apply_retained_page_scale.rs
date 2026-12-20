use super::*;

pub(super) fn apply_retained_page_scale(
    app: &mut crate::app::App,
    node: uuid::Uuid,
    scale: f32,
    session: &mut dyn inker::DocumentSession<netrender::Scene>,
) {
    match session.set_page_zoom(scale) {
        Ok(state) => app.content.note_page_zoom(node, app_page_zoom_facts(state)),
        Err(inker::SessionError::Unsupported(reason)) => {
            tracing::debug!(%node, scale, %reason, "retained session does not offer page zoom");
        },
        Err(error) => {
            let error = error.to_string();
            tracing::warn!(%node, scale, %error, "retained page zoom apply failed");
            app.note(crate::observe::AppEvent::AffordanceUnavailable {
                what: "page-zoom",
                target: error,
            });
        },
    }
}
