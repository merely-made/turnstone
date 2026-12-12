// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Live Cambium pane stylesheet, in layout pixels, bound exclusively to
/// canonical Tabard custom properties across Settings, Arrange, Roster,
/// Inspector, Trail, and Gloss panes.
pub(crate) fn cambium_sheet(appearance: &crate::shell_services::AppearanceConfig) -> String {
    let zoom = appearance.zoom();
    let (z12, z13) = (12.0 * zoom, 13.0 * zoom);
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
        .radio {{ font-size: {z13:.2}px; }} \
        .toggle {{ font-size: {z13:.2}px; }} \
        .provenance-line {{ font-size: {z13:.2}px; }} \
        .provenance-badge, .provenance-chip .disclosure-trigger, .provenance-evidence-key, .provenance-evidence-value {{ font-size: {z12:.2}px; }}"
    );
    themed_sheet(appearance, format!("{sheet}\n{}", cambium::SHELL_CSS))
}
