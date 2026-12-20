pub(in super::super) fn app_page_zoom_facts(
    state: inker::DocumentZoomState,
) -> crate::content::PageZoomFacts {
    crate::content::PageZoomFacts {
        requested: state.requested,
        applied: state.applied,
        min: state.min,
        max: state.max,
    }
}
