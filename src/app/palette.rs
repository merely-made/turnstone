use crate::action::{Action, Effect};
use crate::observe::AppEvent;
use crate::panes::PaneContent;

use super::{App, pane_label};

pub(crate) const DEFAULT_KEPT_COMMANDS: [&str; 8] = [
    cambium::catalogue::ids::NAV_BACK,
    cambium::catalogue::ids::NAV_FORWARD,
    cambium::catalogue::ids::NAV_RELOAD,
    cambium::catalogue::ids::NAV_STOP,
    "turnstone:toggle-node-content",
    "turnstone:open-in-workbench",
    cambium::catalogue::ids::VIEW_FIT,
    cambium::catalogue::ids::SESSION_SAVE,
];

pub(crate) const CONTEXT_COMMANDS: &str = "context";
const STATIC_COMMANDS: &str = "turnstone";
pub(crate) const ALL_COMMANDS_ROW: &str = "All commands\u{2026}";

pub(crate) struct CommandCatalog {
    pub(crate) set: cambium::CommandSet,
    actions: std::collections::HashMap<String, Action>,
    ids: std::collections::HashMap<String, String>,
}

pub(crate) struct CommandKeepStates {
    registered: std::collections::HashSet<String>,
    kept: std::collections::HashSet<String>,
}

#[cfg(test)]
#[path = "palette/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "palette/command_menu_tests.rs"]
mod command_menu_tests;

#[path = "palette/app_lower_denizen_actions.rs"]
mod app_lower_denizen_actions;
#[path = "palette/app_place_collection_actions.rs"]
mod app_place_collection_actions;
#[path = "palette/collection_id_suffix.rs"]
mod collection_id_suffix;
#[path = "palette/command_catalog_id_of.rs"]
mod command_catalog_id_of;
#[path = "palette/command_keep_states_of.rs"]
mod command_keep_states_of;
#[path = "palette/context_palette.rs"]
mod context_palette;
use collection_id_suffix::collection_id_suffix;
#[path = "palette/collection_id_hex.rs"]
mod collection_id_hex;
#[path = "palette/tell_rows_apart.rs"]
mod tell_rows_apart;
use collection_id_hex::collection_id_hex;

/// Earlier host-only palette rows were stored by label. Upgrade only known
/// static rows; a transient menu entry must never become a saved capability.
pub(super) fn migrate_choices(mut choices: cambium::CommandChoices) -> cambium::CommandChoices {
    let aliases: std::collections::BTreeMap<_, _> = crate::action::palette_actions()
        .into_iter()
        .filter_map(|(label, a)| {
            let id = crate::action::placement_id(&a)?;
            cambium::catalogue::command(&id)
                .is_none()
                .then_some((label, id))
        })
        .collect();
    for list in [
        &mut choices.added,
        &mut choices.removed,
        &mut choices.recent,
    ] {
        let mut seen = std::collections::BTreeSet::new();
        list.retain_mut(|id| {
            if let Some(key) = aliases.get(id) {
                *id = key.clone();
            }
            seen.insert(id.clone())
        });
    }
    choices
}
