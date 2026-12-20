pub(super) fn apply_page_scale(
    app: &mut crate::app::App,
    node: uuid::Uuid,
    scale: f32,
    producer: &mut dyn inker::SurfaceProducer,
) {
    let result = match producer.set_page_zoom(scale) {
        Ok(state) => {
            app.content
                .note_page_zoom(node, super::app_page_zoom_facts(state));
            Ok(())
        },
        Err(inker::SurfaceError::Unsupported(_)) => {
            producer.apply_settings(&inker::SurfaceSettings {
                zoom_factor: f64::from(scale),
                ..Default::default()
            })
        },
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        let error = error.to_string();
        tracing::warn!(%node, scale, %error, "page zoom apply failed");
        app.note(crate::observe::AppEvent::AffordanceUnavailable {
            what: "page-zoom",
            target: error,
        });
    }
}
