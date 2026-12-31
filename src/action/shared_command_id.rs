use super::*;

pub fn shared_command_id(action: &Action) -> Option<&'static str> {
    use cambium::catalogue::ids;
    Some(match action {
        #[cfg(feature = "authoring")]
        Action::ClipAndLink => crate::app::notebook::LINK.id,
        #[cfg(feature = "authoring")]
        Action::ClipToNotebook { choose } => crate::app::notebook::operation(*choose).id,
        Action::HistoryMenu(false) => "nav:back-history",
        Action::HistoryMenu(true) => "nav:forward-history",
        Action::CustomizeControls(_) => "ui:customize",
        Action::TabHistory(false) => "tab:back",
        Action::TabHistory(true) => "tab:forward",
        Action::NavBack => ids::NAV_BACK,
        Action::NavForward => ids::NAV_FORWARD,
        Action::Reload => ids::NAV_RELOAD,
        Action::Stop => ids::NAV_STOP,
        Action::FitView => ids::VIEW_FIT,
        Action::FoldSelection => ids::FOLD_SELECTION,
        Action::ExpandFold => ids::FOLD_EXPAND,
        Action::TogglePhysics => ids::PHYSICS_TOGGLE,
        Action::DeleteFocusedNode => ids::NODE_DELETE,
        Action::SaveSession => ids::SESSION_SAVE,
        Action::ResetToSeed => ids::ARRANGEMENT_RESET_TO_SEED,
        Action::SetSeed => ids::ARRANGEMENT_SET_SEED,
        Action::RestoreRecipeSeed => ids::ARRANGEMENT_RESTORE_RECIPE_SEED,
        Action::DismissRetained => ids::ARRANGEMENT_DISMISS_RETAINED,
        Action::ToggleForegroundPin => ids::NODE_FOREGROUND_PIN,
        Action::GrowTiles => ids::TILE_GROW,
        Action::ShrinkTiles => ids::TILE_SHRINK,
        Action::ToggleTerritory => ids::VIEW_TERRITORY,
        Action::SummonPane(kind) => match kind.as_str() {
            crate::panes::kind::SETTINGS => ids::PANE_SETTINGS,
            crate::panes::kind::TRAIL => ids::PANE_TRAIL,
            crate::panes::kind::WORKBENCH => ids::PANE_WORKBENCH,
            _ => return None,
        },
        _ => return None,
    })
}
