pub(super) fn canonical_viewer_override(viewer: Option<String>) -> Option<String> {
    viewer.map(|engine_id| {
        if engine_id == inker::routing::ENGINE_GENET_WEB {
            inker::routing::ENGINE_GENET_LIVERY.to_string()
        } else {
            engine_id
        }
    })
}
