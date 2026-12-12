// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The control tokens of `chrome.css`, in stylesheet order. One line per thing the
// sheet paints or measures: kind, name, legacy variables, then the default.

/// `chrome.css` and its control tokens.
pub const CHROME: ControlSheet = ControlSheet {
    name: "chrome",
    label: "Chrome",
    file: "chrome.css",
    prefix: TURNSTONE_PREFIX,
    legacy_prefixes: &LEGACY_PREFIXES,
    drawn_selectors: &DRAWN_SELECTORS,
    measured_selectors: &MEASURED_SELECTORS,
    tokens: control_tokens! [
        Color "omni-background" [] => "var(--tabard-color-bg, rgb(24, 30, 44))";
        Color "omni-border" [] => "var(--tabard-color-text-dim, rgb(70, 82, 110))";
        Length "omni-radius" [] => "var(--tabard-radius-4, 8px)";
        Length "omni-padding" [] => "var(--tabard-space-4, 8px)";
        Color "omni-input-text" [] => "var(--tabard-color-text-header, rgb(238, 242, 250))";
        Length "omni-input-font-size" [] => "var(--tabard-font-interface-size, 16px)";
        Length "omni-input-padding" [] => "var(--tabard-space-3, 6px) var(--tabard-space-4, 8px)";
        Color "omni-input-background" [] => "var(--tabard-color-surface-2, rgb(15, 19, 30))";
        Length "omni-input-radius" [] => "var(--tabard-radius-3, 6px)";
        Color "omni-input-preedit-text" [] => "var(--tabard-color-secondary, rgb(180, 200, 255))";
        Color "omni-row-text" [] => "var(--tabard-color-text, rgb(216, 222, 234))";
        Length "omni-row-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Length "omni-row-padding" [] => "var(--tabard-space-3, 5px) var(--tabard-space-4, 8px)";
        Color "omni-row-sel-text" [] => "var(--tabard-color-on-primary, rgb(28, 22, 10))";
        Length "omni-row-sel-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Length "omni-row-sel-padding" [] => "var(--tabard-space-3, 5px) var(--tabard-space-4, 8px)";
        Color "omni-row-sel-background" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Length "omni-row-sel-radius" [] => "var(--tabard-radius-3, 6px)";
        Length "omni-keep-padding" [] => "var(--tabard-space-1, 1px) var(--tabard-space-3, 6px)";
        Length "omni-keep-font-size" [] => "var(--tabard-font-label-size, 11px)";
        Color "omni-keep-border" [] => "var(--tabard-color-text-dim, rgb(70, 82, 110))";
        Length "omni-keep-radius" [] => "var(--tabard-radius-2, 4px)";
        Color "omni-row-muted-text" [] => "var(--tabard-color-text-dim, rgb(140, 148, 165))";
        Length "omni-row-muted-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Length "omni-row-muted-padding" [] => "var(--tabard-space-3, 5px) var(--tabard-space-4, 8px)";
        Color "whereami-text" [] => "var(--tabard-color-text-dim, rgb(170, 178, 195))";
        Color "whereami-background" [] => "var(--tabard-color-surface, rgb(20, 25, 38))";
        Length "whereami-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "whereami-padding" [] => "var(--tabard-space-1, 2px) var(--tabard-space-5, 12px)";
        Length "browser-strip-gap" [] => "var(--tabard-space-3, 5px)";
        Color "browser-strip-text" [] => "var(--tabard-color-text, rgb(216, 222, 234))";
        Color "browser-strip-background" [] => "var(--tabard-color-surface, rgb(20, 25, 38))";
        Color "browser-strip-border" [] => "var(--tabard-color-text-dim, rgb(52, 62, 86))";
        Length "browser-strip-padding" [] => "var(--tabard-space-2, 3px) var(--tabard-space-5, 12px)";
        Color "browser-loading-border-bottom" [] => "var(--tabard-color-primary, rgb(206, 84, 47))";
        Length "browser-button-base-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "browser-button-base-padding" [] => "var(--tabard-space-2, 4px) var(--tabard-space-4, 8px)";
        Length "browser-button-base-radius" [] => "var(--tabard-radius-3, 6px)";
        Color "browser-button-text" [] => "var(--tabard-color-text-header, rgb(238, 242, 250))";
        Color "browser-button-background" [] => "var(--tabard-color-surface-2, rgb(36, 44, 62))";
        Color "browser-button-border" [] => "var(--tabard-color-text-dim, rgb(70, 82, 110))";
        Color "browser-button-disabled-text" [] => "var(--tabard-color-text-disabled, rgb(104, 112, 130))";
        Color "browser-button-disabled-background" [] => "var(--tabard-color-surface, rgb(25, 30, 43))";
        Color "browser-button-disabled-border" [] => "var(--tabard-color-surface-2, rgb(45, 53, 71))";
        Color "browser-status-text" [] => "var(--tabard-color-text-dim, rgb(170, 178, 195))";
        Length "browser-status-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "browser-status-padding" [] => "var(--tabard-space-2, 4px) var(--tabard-space-4, 7px)";
        Length "document-find-gap" [] => "var(--tabard-space-3, 5px)";
        Color "document-find-text" [] => "var(--tabard-color-text, rgb(216, 222, 234))";
        Color "document-find-background" [] => "var(--tabard-color-surface, rgb(20, 25, 38))";
        Color "document-find-border" [] => "var(--tabard-color-text-dim, rgb(70, 82, 110))";
        Length "document-find-radius" [] => "var(--tabard-radius-4, 9px)";
        Length "document-find-padding" [] => "var(--tabard-space-3, 5px) var(--tabard-space-4, 7px)";
        Color "document-find-query-text" [] => "var(--tabard-color-text-header, rgb(238, 242, 250))";
        Length "document-find-query-font-size" [] => "var(--tabard-font-interface-size, 13px)";
        Length "document-find-query-padding" [] => "var(--tabard-space-2, 4px) var(--tabard-space-4, 7px)";
        Color "document-find-query-background" [] => "var(--tabard-color-surface-2, rgb(15, 19, 30))";
        Length "document-find-query-radius" [] => "var(--tabard-radius-3, 6px)";
        Color "document-find-result-text" [] => "var(--tabard-color-text-dim, rgb(170, 178, 195))";
        Length "document-find-result-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "document-find-result-padding" [] => "var(--tabard-space-2, 4px) var(--tabard-space-4, 7px)";
        Length "decision-card-gap" [] => "var(--tabard-space-4, 7px)";
        Color "decision-card-text" [] => "var(--tabard-color-text, rgb(216, 222, 234))";
        Color "decision-card-background" [] => "var(--tabard-color-surface, rgb(20, 25, 38))";
        Color "decision-card-border" [] => "var(--tabard-color-text-dim, rgb(70, 82, 110))";
        Length "decision-card-radius" [] => "var(--tabard-radius-4, 9px)";
        Length "decision-card-padding" [] => "var(--tabard-space-5, 10px) var(--tabard-space-5, 12px)";
        Color "decision-prompt-text" [] => "var(--tabard-color-text-header, rgb(238, 242, 250))";
        Length "decision-prompt-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Color "decision-status-text" [] => "var(--tabard-color-text-dim, rgb(170, 178, 195))";
        Length "decision-status-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Color "decision-error-text" [] => "var(--tabard-color-danger, rgb(244, 142, 132))";
        Length "decision-error-font-size" [] => "var(--tabard-font-label-size, 12px)";
        Length "decision-row-gap" [] => "var(--tabard-space-4, 7px)";
        Color "decision-input-text" [] => "var(--tabard-color-text-header, rgb(238, 242, 250))";
        Length "decision-input-font-size" [] => "var(--tabard-font-interface-size, 13px)";
        Length "decision-input-padding" [] => "var(--tabard-space-3, 5px) var(--tabard-space-4, 7px)";
        Color "decision-input-background" [] => "var(--tabard-color-surface-2, rgb(15, 19, 30))";
        Color "decision-input-border" [] => "var(--tabard-color-surface-2, rgb(52, 62, 86))";
        Length "decision-input-radius" [] => "var(--tabard-radius-3, 6px)";
        Color "decision-input-active-border" [] => "var(--tabard-color-primary, rgb(232, 150, 40))";
        Color "chrome-pane-background" [] => "var(--tabard-color-bg, rgb(22, 27, 40))";
        Color "pane-label-text" [] => "var(--tabard-color-text-dim, rgb(190, 198, 214))";
        Length "pane-label-font-size" [] => "var(--tabard-font-interface-size, 14px)";
        Length "pane-label-padding" [] => "var(--tabard-space-5, 10px) var(--tabard-space-6, 14px)";
        Color "title-frame-text" [] => "var(--tabard-color-text-header)";
        Color "title-frame-background" [] => "var(--tabard-color-surface)";
        Color "title-context-text" [] => "var(--tabard-color-text-dim)";
        Color "stone-border" [] => "var(--tabard-color-primary)";
        Color "stone-vein-background" [] => "var(--tabard-color-text-dim)";
        Color "omni-input-selected-text" [] => "var(--tabard-color-on-primary)";
        Color "omni-input-selected-background" [] => "var(--tabard-color-primary)";
        Color "omni-keep-text" [] => "var(--tabard-color-text-dim)";
        Color "whereami-border" [] => "var(--tabard-color-text-dim)";
        Color "document-find-read-query-border" [] => "var(--tabard-color-surface-2)";
    ],
};
