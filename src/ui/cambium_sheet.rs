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
        .pane, .grid {{ background-color: var(--tabard-color-bg); color: var(--tabard-color-text); font-size: {z13:.2}px; }} \
        .arrange-pane, .settings-pane {{ box-sizing: border-box; padding: 10px 14px; }} \
        .grid-header, .grid-row-odd, .tablist, .wb-body, .graph-canvas-swatch {{ background-color: var(--tabard-color-surface); }} \
        .grid-row-selected {{ background-color: var(--tabard-color-primary); }} \
        .grid-cell, .detail-value, .graph-canvas-swatch-label {{ color: var(--tabard-color-text); }} \
        .grid-cell {{ font-size: {z13:.2}px; }} \
        .grid-row-selected .grid-cell {{ color: var(--tabard-color-on-primary); }} \
        .grid-header-cell, .pane-empty, .detail-section-title, .detail-key, .wb-body {{ color: var(--tabard-color-text-dim); font-size: {z12:.2}px; }} \
        .tab {{ color: var(--tabard-color-text-dim); }} \
        .tab.selected {{ color: var(--tabard-color-primary); background-color: var(--tabard-color-bg); }} \
        .graph-canvas-swatch {{ border-color: var(--tabard-color-surface-2); }} \
        .graph-canvas-swatch-expand {{ color: var(--tabard-color-text-dim); background-color: var(--tabard-color-surface-2); }} \
        .list-section-title, .setting-label {{ color: var(--tabard-color-text-dim); font-size: {z12:.2}px; }} \
        .list-row, .setting-row {{ color: var(--tabard-color-text); font-size: {z13:.2}px; }} \
        .list-row.muted, .setting-unsupported {{ color: var(--tabard-color-text-dim); }} \
        .list-row.action {{ color: var(--tabard-color-primary); }} \
        .setting-apply, .setting-reload {{ color: var(--tabard-color-text-header); background-color: var(--tabard-color-surface); border: 1px solid var(--tabard-color-text-dim); border-radius: 5px; padding: 4px 10px; font-size: {z13:.2}px; }} \
        .setting-danger {{ color: var(--tabard-color-danger); border-color: var(--tabard-color-danger); }} \
        .pack-switch-row {{ display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 4px 0; }} \
        .pack-switch-label {{ min-width: 10em; }} \
        .pack-switch[aria-pressed=true] {{ color: var(--tabard-color-text-header); background-color: var(--tabard-color-surface-2); border-color: var(--tabard-color-primary); }} \
        .radio {{ color: var(--tabard-color-text); font-size: {z13:.2}px; }} \
        .toggle {{ color: var(--tabard-color-text); font-size: {z13:.2}px; }} \
        .radio.selected {{ color: var(--tabard-color-primary); }} \
        .provenance-chip {{ padding: 6px 0; }} \
        .provenance-line {{ display: flex; flex-wrap: wrap; align-items: baseline; gap: 6px; color: var(--tabard-color-text); font-size: {z13:.2}px; }} \
        .provenance-badge {{ color: var(--tabard-color-text-header); background-color: var(--tabard-color-surface-2); border: 1px solid var(--tabard-color-text-dim); border-radius: 5px; padding: 0 6px; font-size: {z12:.2}px; }} \
        .provenance-chip .disclosure-trigger {{ color: var(--tabard-color-text-dim); background-color: transparent; border: 0; padding: 4px 0; font-size: {z12:.2}px; }} \
        .provenance-evidence-row {{ padding: 2px 0; }} \
        .provenance-evidence-key {{ display: block; color: var(--tabard-color-text-dim); font-size: {z12:.2}px; }} \
        .provenance-evidence-value {{ display: block; color: var(--tabard-color-text); font-size: {z12:.2}px; white-space: normal; overflow-wrap: anywhere; }} \
        .slider-track {{ background-color: var(--tabard-color-text-dim); }} \
        .slider-thumb {{ background-color: var(--tabard-color-primary); border-color: var(--tabard-color-text-dim); }}"
    );
    themed_sheet(appearance, format!("{sheet}\n{}", cambium::SHELL_CSS))
}
