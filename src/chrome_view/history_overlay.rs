use super::*;

/// The history page's model, settings, focused control, loading state and
/// place over the workspace.
pub(super) type HistoryOverlay = (
    crate::history_page::HistoryPageModel,
    crate::history_page::EffectiveHistoryConfig,
    Option<usize>,
    bool,
    crate::surface::Rect,
);

/// The open history page, when no Read pane is showing it.
pub(super) fn history_overlay(
    app: &App,
    chrome: &crate::shell_services::ShellChromeConfig,
    sizes: &[(usize, f32, f32)],
) -> Option<HistoryOverlay> {
    if !app.history_page.open || app.history_page_read_pane().is_some() {
        return None;
    }
    let (_, pw, ph) = sizes
        .iter()
        .find(|(slot, _, _)| *slot == 0)
        .copied()
        .unwrap_or((0, app.viewport.0, app.viewport.1));
    let scale = chrome.layout_scale(0).max(0.01);
    let raw = workspace_area(
        chrome,
        true,
        pw.round().max(1.0) as u32,
        ph.round().max(1.0) as u32,
    );
    let area = crate::surface::Rect::new(
        raw.x / scale,
        raw.y / scale,
        raw.w / scale,
        raw.h / scale,
    );
    Some((
        app.history_page.model.clone(),
        app.effective_history_config(),
        app.history_page.focused_control,
        app.history_page.loading,
        area,
    ))
}
