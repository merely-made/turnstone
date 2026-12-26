use super::*;

pub(crate) fn cambium_sheet(appearance: &crate::shell_services::AppearanceConfig) -> String {
    let zoom = appearance.zoom();
    let (z12, z13, z15) = (12.0 * zoom, 13.0 * zoom, 15.0 * zoom);
    let base = cambium_pane_sheet();
    let sheet = format!(
        "{base} \
        .pane, .grid {{ font-size: {z13:.2}px; }} \
        .arrange-pane, .settings-pane {{ box-sizing: border-box; padding: 10px 14px; }} \
        .grid-cell {{ font-size: {z13:.2}px; }} \
        .grid-header-cell, .pane-empty, .detail-section-title, .detail-key, .wb-body {{ font-size: {z12:.2}px; }} \
        .list-section-title, .setting-label {{ font-size: {z12:.2}px; }} \
        .list-row, .setting-row {{ font-size: {z13:.2}px; }} \
        .setting-apply, .setting-reload {{ border-radius: 5px; padding: 4px 10px; font-size: {z13:.2}px; }} \
        .pack-switch-row {{ display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 4px 0; }} \
        .pack-switch-label {{ min-width: 10em; }} \
        .pack-switch-controls {{ display: flex; flex-wrap: wrap; align-items: center; gap: 6px; flex: 1 1 0; min-width: 12em; }} \
        .wb-not-shown-heading {{ font-size: {z15:.2}px; }} \
        .radio {{ font-size: {z13:.2}px; }} \
        .toggle {{ font-size: {z13:.2}px; }}"
    );
    themed_sheet(
        appearance,
        format!("{sheet}\n{}\n{FOCUS_CSS}", cambium::SHELL_CSS),
    )
}
