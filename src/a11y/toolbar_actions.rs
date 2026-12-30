use super::*;

pub(super) fn toolbar_actions(app: &App) -> Vec<(String, String, crate::action::Action)> {
    use crate::action::Action;
    use crate::panes::{RailCommand, activity_entries};
    let chrome = app.shell_chrome_config();
    if !chrome.projects_shellbar() {
        return Vec::new();
    }
    let on_rail = |pane: &str| {
        chrome.layout.activity_rail
            && activity_entries(&app.project)
                .iter()
                .any(|entry| matches!(entry.command, RailCommand::Pane(id) if id == pane))
    };
    let mut actions = vec![
        (
            "turnstone/chrome/read".into(),
            "Read page".into(),
            Action::SetWorkspaceMap(false),
        ),
        (
            "turnstone/chrome/focus-map".into(),
            "Switch to Map".into(),
            Action::FocusMap,
        ),
        (
            "turnstone/chrome/map".into(),
            "Reveal document in map".into(),
            Action::SetWorkspaceMap(true),
        ),
    ];
    for (forward, id, label) in [
        (false, "previous", "Previous page in this tab"),
        (true, "next", "Next page in this tab"),
    ] {
        if app.tab_history_available(forward) {
            actions.push((
                format!("turnstone/chrome/tab/{id}"),
                label.into(),
                Action::TabHistory(forward),
            ));
        }
    }
    for (_, kind) in crate::panes::pane_palette_entries() {
        if matches!(
            kind.as_str(),
            crate::panes::kind::GRAPH | crate::panes::kind::WORKBENCH
        ) {
            continue;
        }
        if let Some(definition) =
            crate::panes::pane_definition(kind.as_str()).filter(|_| !on_rail(kind.as_str()))
        {
            actions.push((
                format!("turnstone/chrome/panes/{}", definition.id),
                format!("Toggle {} pane", definition.display_name),
                Action::ToggleToolPane(kind),
            ));
        }
    }
    actions
}
