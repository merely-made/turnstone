// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The control tokens of `cambium_host.css`, in stylesheet order. One line per thing the
// sheet paints or measures: kind, name, legacy variables, then the default.

/// `cambium_host.css` and its control tokens.
pub const CAMBIUM_HOST: ControlSheet = ControlSheet {
    name: "cambium-host",
    label: "Cambium host",
    file: "cambium_host.css",
    prefix: TURNSTONE_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "grid-background" [] => "var(--tabard-color-bg, rgb(22, 27, 40))";
        Color "grid-text" [] => "var(--tabard-color-text, rgb(210, 216, 230))";
        Length "grid-font-size" [] => "var(--tabard-font-interface-size, 13px)";
        Color "grid-header-background" [] => "var(--tabard-color-surface, rgb(28, 34, 50))";
        Color "grid-header-cell-text" [] => "var(--tabard-color-text-dim, rgb(150, 160, 180))";
        Length "grid-header-cell-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "grid-header-cell-padding" [] => "var(--tabard-space-3, 6px) 10px";
        Color "grid-row-odd-background" [] => "var(--tabard-color-surface, rgb(25, 30, 44))";
        Color "grid-row-selected-background" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Color "grid-cell-text" [] => "var(--tabard-color-text, rgb(200, 208, 224))";
        Length "grid-cell-padding" [] => "5px 10px";
        Color "grid-row-selected-cell-text" [] => "var(--tabard-color-on-primary, rgb(28, 22, 10))";
        Color "pane-background" [] => "var(--tabard-color-bg, rgb(22, 27, 40))";
        Color "tablist-background" [] => "var(--tabard-color-surface, rgb(18, 22, 33))";
        Color "tab-text" [] => "var(--tabard-color-text-dim, rgb(150, 160, 180))";
        Length "tab-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "tab-selected-text" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Color "tab-selected-background" [] => "var(--tabard-color-bg, rgb(22, 27, 40))";
        Color "pane-empty-text" [] => "var(--tabard-color-text-dim, rgb(120, 130, 150))";
        Length "pane-empty-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "pane-empty-padding" [] => "var(--tabard-space-5, 12px)";
        Color "list-section-title-text" [] => "var(--tabard-color-text-dim, rgb(150, 160, 180))";
        Length "list-section-title-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "list-section-title-padding" [] => "10px 14px var(--tabard-space-2, 4px) 14px";
        Color "list-row-text" [] => "var(--tabard-color-text, rgb(200, 208, 224))";
        Length "list-row-font-size" [] => "var(--tabard-font-interface-size, 13px)";
        Length "list-row-padding" [] => "5px 14px";
        Color "list-row-muted-text" [] => "var(--tabard-color-text-dim, rgb(120, 130, 150))";
        Color "list-row-action-text" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Color "detail-section-title-text" [] => "var(--tabard-color-text-dim, rgb(150, 160, 180))";
        Length "detail-section-title-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "detail-section-title-padding" [] => "10px 14px var(--tabard-space-2, 4px) 14px";
        Length "detail-row-padding" [] => "3px 14px";
        Color "detail-key-text" [] => "var(--tabard-color-text-dim, rgb(150, 160, 180))";
        Length "detail-key-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "detail-value-text" [] => "var(--tabard-color-text, rgb(200, 208, 224))";
        Length "detail-value-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "wb-body-text" [] => "var(--tabard-color-text-dim, rgb(120, 130, 150))";
        Length "wb-body-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "wb-body-padding" [] => "var(--tabard-space-5, 12px)";
        Color "wb-body-background" [] => "var(--tabard-color-surface, rgb(25, 30, 44))";
        Color "graph-canvas-swatch-background" [] => "var(--tabard-color-surface, rgb(18, 22, 33))";
        Color "graph-canvas-swatch-border" [] => "var(--tabard-color-surface-2, rgb(52, 62, 86))";
        Length "graph-canvas-swatch-radius" [] => "7px";
        Color "graph-canvas-swatch-label-text" [] => "var(--tabard-color-text, rgb(196, 204, 220))";
        Length "graph-canvas-swatch-label-font-size" [] => "var(--tabard-font-label-size, 10px)";
        Color "graph-canvas-swatch-expand-text" [] => "var(--tabard-color-text-dim, rgb(150, 160, 180))";
        Length "graph-canvas-swatch-expand-font-size" [] => "var(--tabard-font-label-size, 10px)";
        Color "graph-canvas-swatch-expand-background" [] => "var(--tabard-color-surface-2, rgb(28, 34, 50))";
        Length "graph-canvas-swatch-expand-radius" [] => "var(--tabard-radius-2, 4px)";
        Length "graph-canvas-swatch-expand-padding" [] => "var(--tabard-space-1, 2px) 5px";
        Color "radio-text" [] => "var(--tabard-color-text, rgb(220, 226, 238))";
        Length "radio-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Color "toggle-text" [] => "var(--tabard-color-text, rgb(220, 226, 238))";
        Length "toggle-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Color "radio-selected-text" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Color "pane-text" [] => "var(--tabard-color-text)";
        Color "setting-label-text" [] => "var(--tabard-color-text-dim)";
        Color "setting-row-text" [] => "var(--tabard-color-text)";
        Color "setting-unsupported-text" [] => "var(--tabard-color-text-dim)";
        Color "setting-apply-text" [] => "var(--tabard-color-text-header)";
        Color "setting-apply-background" [] => "var(--tabard-color-surface)";
        Color "setting-apply-border" [] => "var(--tabard-color-text-dim)";
        Color "setting-reload-text" [] => "var(--tabard-color-text-header)";
        Color "setting-reload-background" [] => "var(--tabard-color-surface)";
        Color "setting-reload-border" [] => "var(--tabard-color-text-dim)";
        Color "setting-danger-text" [] => "var(--tabard-color-danger)";
        Color "setting-danger-border" [] => "var(--tabard-color-danger)";
        Color "pack-switch-pressed-text" [] => "var(--tabard-color-text-header)";
        Color "pack-switch-pressed-background" [] => "var(--tabard-color-surface-2)";
        Color "pack-switch-pressed-border" [] => "var(--tabard-color-primary)";
        Color "slider-track-background" [] => "var(--tabard-color-text-dim)";
        Color "slider-thumb-background" [] => "var(--tabard-color-primary)";
        Color "slider-thumb-border" [] => "var(--tabard-color-text-dim)";
        Length "provenance-chip-padding" [] => "var(--tabard-space-3, 6px) 0";
        Length "provenance-line-gap" [] => "var(--tabard-space-3, 6px)";
        Color "provenance-line-text" [] => "var(--tabard-color-text)";
        Length "provenance-line-font-size" [] => "var(--tabard-font-interface-size, 13px)";
        Color "provenance-badge-text" [] => "var(--tabard-color-text-header)";
        Color "provenance-badge-background" [] => "var(--tabard-color-surface-2)";
        Color "provenance-badge-border" [] => "var(--tabard-color-text-dim)";
        Length "provenance-badge-radius" [] => "5px";
        Length "provenance-badge-padding" [] => "0 var(--tabard-space-3, 6px)";
        Length "provenance-badge-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "provenance-trigger-text" [] => "var(--tabard-color-text-dim)";
        Length "provenance-trigger-padding" [] => "var(--tabard-space-2, 4px) 0";
        Length "provenance-trigger-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "provenance-evidence-row-padding" [] => "var(--tabard-space-1, 2px) 0";
        Color "provenance-evidence-key-text" [] => "var(--tabard-color-text-dim)";
        Length "provenance-evidence-key-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "provenance-evidence-value-text" [] => "var(--tabard-color-text)";
        Length "provenance-evidence-value-font-size" [] => "var(--tabard-font-label-size, 12px)";
    ],
};
