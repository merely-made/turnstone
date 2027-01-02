use super::*;

pub(crate) fn host_input_focus(app: &App) -> Option<accesskit::NodeId> {
    let control = app
        .history_page
        .focused_control
        .and_then(|index| history_page::control(app, index))
        .map(|(id, _)| id);
    control
        .or_else(|| {
            app.omnibar
                .open
                .then(|| node_id_for_path("turnstone/chrome/omnibar"))
        })
        .or_else(|| app.history_page.open.then(history_page::region))
}
