use super::*;

pub(crate) fn focus_host_input(app: &mut App, target: accesskit::NodeId) -> bool {
    if !app.omnibar.open || node_id_for_path("turnstone/chrome/omnibar") != target {
        return false;
    }
    app.history_page.focused_control = None;
    app.focus = crate::surface::FocusTarget::Chrome;
    true
}

pub(crate) fn focus_history_control(app: &mut App, route: &A11yRoute) -> bool {
    let A11yRoute::HistoryControl { index, action } = route else {
        return false;
    };
    if history_page::control(app, *index).is_none_or(|(_, current)| current != *action) {
        return false;
    }
    app.history_page.focused_control = Some(*index);
    app.focus = crate::surface::FocusTarget::Chrome;
    true
}
