// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The control tokens of `knot_authoring/knot.css`, in stylesheet order. One line per thing the
// sheet paints or measures: kind, name, legacy variables, then the default.

/// `knot_authoring/knot.css` and its control tokens.
pub const KNOT: ControlSheet = ControlSheet {
    name: "knot",
    label: "Knot",
    file: "knot_authoring/knot.css",
    prefix: TURNSTONE_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "knot-root-background" [] => "var(--tabard-color-bg, rgb(22, 27, 40))";
        Color "knot-root-text" [] => "var(--tabard-color-text, rgb(205, 212, 226))";
        Color "knot-toolbar-background" [] => "var(--tabard-color-surface, rgb(18, 22, 33))";
        Length "knot-toolbar-padding" [] => "var(--tabard-space-3, 6px) var(--tabard-space-5, 10px)";
        Color "knot-title-text" [] => "var(--tabard-color-text, rgb(205, 212, 226))";
        Length "knot-title-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "knot-status-text" [] => "var(--tabard-color-text-dim, rgb(140, 153, 176))";
        Length "knot-status-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "knot-save-text" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Color "knot-save-background" [] => "var(--tabard-color-surface-2, rgb(28, 34, 50))";
        Color "knot-save-border" [] => "var(--tabard-color-border, rgb(52, 62, 86))";
        Length "knot-save-padding" [] => "var(--tabard-space-2, 3px) var(--tabard-space-5, 10px)";
        Color "knot-effect-text" [] => "var(--tabard-color-accent, rgb(103, 184, 235))";
        Color "knot-effect-background" [] => "var(--tabard-color-surface-2, rgb(28, 34, 50))";
        Color "knot-effect-border" [] => "var(--tabard-color-border, rgb(52, 62, 86))";
        Length "knot-effect-padding" [] => "var(--tabard-space-2, 3px) var(--tabard-space-5, 10px)";
        Length "knot-citations-padding" [] => "var(--tabard-space-3, 6px) var(--tabard-space-5, 10px)";
        Length "knot-citations-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "knot-citation-toggle-text" [] => "var(--tabard-color-text, rgb(205, 212, 226))";
        Color "knot-citation-toggle-background" [] => "var(--tabard-color-surface-2, rgb(28, 34, 50))";
        Length "knot-citation-toggle-padding" [] => "var(--tabard-space-1, 2px) var(--tabard-space-4, 8px)";
        Color "knot-citation-toggle-border" [] => "var(--tabard-color-border, rgb(52, 62, 86))";
        Length "knot-quote-views-gap" [] => "var(--tabard-space-5, 10px)";
        Length "knot-quote-views-compact-gap" [] => "var(--tabard-space-2, 4px)";
        Color "knot-quote-tiles-background" [] => "var(--tabard-color-surface, rgb(18, 22, 33))";
        Color "knot-quote-share-background" [] => "var(--tabard-color-surface-2, rgb(34, 54, 76))";
        Color "knot-quote-share-text" [] => "var(--tabard-color-text-header, rgb(229, 237, 247))";
        Color "knot-quote-share-outline" [] => "var(--tabard-color-border-strong, rgb(64, 87, 110))";
        Color "knot-quote-share-pressed-background" [] => "var(--tabard-color-tertiary, rgb(34, 79, 109))";
        Color "knot-quote-share-count-text" [] => "var(--tabard-color-text-dim, rgb(177, 193, 216))";
        Length "knot-quote-wire-gap" [] => "var(--tabard-space-2, 4px)";
        Length "knot-quote-wire-padding" [] => "var(--tabard-space-2, 3px) var(--tabard-space-2, 4px)";
        Color "knot-quote-wire-background" [] => "var(--tabard-color-bg, rgb(22, 27, 40))";
        Color "knot-quote-wire-text" [] => "var(--tabard-color-accent, rgb(163, 208, 243))";
        Color "knot-quote-wire-reverse-match-text" [] => "var(--tabard-color-primary, rgb(246, 196, 117))";
        Color "knot-quote-wire-reverse-match-background" [] => "rgb(53, 42, 41)";
        Color "knot-quote-wire-pressed-outline" [] => "var(--tabard-color-focus, rgb(102, 162, 208))";
        Color "knot-citation-range-text" [] => "var(--tabard-color-text-dim, rgb(187, 203, 226))";
        Length "knot-citation-range-font-size" [] => "var(--tabard-font-label-size, 11px)";
        Length "knot-quote-passage-row-gap" [] => "var(--tabard-space-2, 4px)";
        Length "knot-passage-range-padding-inline" [] => "var(--tabard-space-2, 4px)";
        Color "knot-quote-link-text" [] => "var(--tabard-color-accent, rgb(163, 208, 243))";
        Color "knot-quote-link-background" [] => "var(--tabard-color-surface-2, rgb(28, 34, 50))";
        Length "knot-quote-link-padding" [] => "var(--tabard-space-2, 3px) var(--tabard-space-4, 8px)";
        Color "knot-quote-link-border" [] => "var(--tabard-color-border, rgb(52, 62, 86))";
        Length "knot-saved-citation-padding" [] => "var(--tabard-space-1, 2px) var(--tabard-space-2, 4px)";
        Color "knot-saved-citation-text" [] => "var(--tabard-color-accent, rgb(163, 208, 243))";
        Length "knot-quote-reverse-padding" [] => "var(--tabard-space-1, 2px) var(--tabard-space-3, 6px)";
        Length "knot-quote-backlinks-gap" [] => "var(--tabard-space-2, 4px)";
        Color "knot-quote-link-active-text" [] => "var(--tabard-color-primary, rgb(246, 196, 117))";
        Length "knot-editor-wrap-padding" [] => "var(--tabard-space-5, 10px)";
        Color "knot-editor-text" [] => "var(--tabard-color-text-header, rgb(218, 224, 236))";
        Color "knot-editor-background" [] => "var(--tabard-color-surface, rgb(25, 30, 44))";
        Length "knot-editor-font-size" [] => "var(--tabard-font-interface-size, 13px)";
        Length "knot-editor-padding" [] => "var(--tabard-space-5, 10px)";
        Color "knot-editor-border" [] => "var(--tabard-color-border, rgb(52, 62, 86))";
        Length "knot-readout-padding" [] => "var(--tabard-space-5, 10px)";
        Color "knot-readout-text" [] => "var(--tabard-color-text-dim, rgb(172, 183, 204))";
        Length "knot-readout-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "syntax-heading-text" [] => "var(--tabard-color-primary, rgb(240, 179, 94))";
        Color "syntax-link-text" [] => "var(--tabard-color-accent, rgb(103, 184, 235))";
        Color "syntax-strong-text" [] => "var(--tabard-color-text-header, rgb(235, 239, 247))";
        Color "syntax-emphasis-text" [] => "var(--tabard-color-text, rgb(194, 205, 224))";
        Color "syntax-code-text" [] => "var(--tabard-color-success, rgb(141, 207, 160))";
        Color "knot-selection-background" [] => "rgba(42, 76, 118, 0.35)";
        Color "knot-selection-text" [] => "var(--tabard-color-text-header, rgb(240, 245, 255))";
    ],
};
