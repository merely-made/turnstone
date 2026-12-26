use super::*;

pub(crate) fn cambium_pane_sheet() -> &'static str {
    static SHEET: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        format!(
            "{}\n{}\n{CAMBIUM_SHEET}",
            cambium::GRAPH_CANVAS_SWATCH_CSS,
            cambium::projection_table::PROJECTION_TABLE_CSS,
        )
    });
    &SHEET
}

pub(crate) fn cambium_shell_sheet() -> &'static str {
    static SHEET: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        format!(
            "{}\n{}\n{FOCUS_CSS}",
            cambium_pane_sheet(),
            cambium::SHELL_CSS
        )
    });
    &SHEET
}
