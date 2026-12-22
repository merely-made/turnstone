use crate::action::{Action, Effect};
use crate::observe::AppEvent;
use crate::panes::PaneContent;

use super::{App, pane_label};

pub(crate) const DEFAULT_KEPT_COMMANDS: [&str; 8] = [
    cambium::catalogue::ids::NAV_BACK,
    cambium::catalogue::ids::NAV_FORWARD,
    cambium::catalogue::ids::NAV_RELOAD,
    cambium::catalogue::ids::NAV_STOP,
    "Toggle live content",
    "Open in tile",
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
#[path = "palette/tell_rows_apart.rs"]
mod tell_rows_apart;
#[path = "palette/collection_id_hex.rs"]
mod collection_id_hex;
use collection_id_hex::collection_id_hex;
