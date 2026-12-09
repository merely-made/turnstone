// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

/// The tile Ask band. Colour comes from Tabard's tokens; the row height is
/// the shell's document row, so the band's rows line up with the tab strip.
const ASK_BAND_CSS: &str = "\
    .ask-band { box-sizing: border-box; width: 100%; height: 100%; \
        display: flex; flex-direction: column; overflow: hidden; \
        color: var(--tabard-color-text); \
        background-color: var(--tabard-color-surface-2); \
        border-bottom: 1px solid var(--tabard-color-text-dim); } \
    .ask-band.ask-focused { border-bottom-color: var(--tabard-color-primary); } \
    .ask-row { flex: 1 1 0; min-height: 0; display: flex; align-items: center; \
        gap: 0.5em; padding: 0 0.75em; overflow: hidden; white-space: nowrap; } \
    .ask-prompt { color: var(--tabard-color-text-header); } \
    .ask-count { color: var(--tabard-color-text-dim); } \
    .ask-line { background-color: var(--tabard-color-bg); } \
    .ask-preedit { text-decoration: underline; } \
    .ask-caret { width: 1px; height: 1.1em; \
        background-color: var(--tabard-color-primary); } \
    .ask-error { color: var(--tabard-color-danger); } \
    .ask-field-active { border-left: 2px solid var(--tabard-color-primary); } \
    .ask-buttons { gap: 0.75em; } \
    .ask-button { padding: 0 0.75em; color: var(--tabard-color-text-header); \
        background-color: var(--tabard-color-surface); \
        border: 1px solid var(--tabard-color-text-dim); cursor: pointer; } \
    .ask-button.ask-selected { border-color: var(--tabard-color-primary); } \
    .ask-button.ask-disabled { color: var(--tabard-color-text-dim); cursor: default; }";

pub(super) fn workbench_sheet() -> &'static str {
    static SHEET: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        format!(
            "{}\n{}\n.wb-single-reading .read-header {{ cursor:grab; }}\n{}",
            crate::ui::CAMBIUM_SHEET,
            cambium::SHELL_CSS,
            ASK_BAND_CSS
        )
    });
    &SHEET
}
