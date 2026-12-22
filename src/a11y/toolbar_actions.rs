use super::*;

pub(super) fn toolbar_actions(app: &App) -> Vec<(String, String, crate::action::Action)> {
    use crate::action::Action;
    if !app.shell_chrome_config().projects_shellbar() {
        return Vec::new();
    }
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
    for (_, kind) in crate::panes::pane_palette_entries() {
        if matches!(
            kind.as_str(),
            crate::panes::kind::GRAPH | crate::panes::kind::WORKBENCH
        ) {
            continue;
        }
        if let Some(definition) = crate::panes::pane_definition(kind.as_str()) {
            actions.push((
                format!("turnstone/chrome/panes/{}", definition.id),
                format!("Toggle {} pane", definition.display_name),
                Action::ToggleToolPane(kind),
            ));
        }
    }
    actions
}
