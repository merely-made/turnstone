use uuid::Uuid;

use crate::action::{Action, Effect, SpaceRef, WbAxis};
use crate::observe::AppEvent;
use crate::panes::{
    GraphId, InsertSide, PaneContent, PaneId, PaneKindId, PaneMultiplicity, PaneNode, kind,
};

use super::App;

#[cfg(test)]
#[path = "pane_arms/tests.rs"]
mod tests;

#[path = "pane_arms/app_reveal_pane.rs"]
mod app_reveal_pane;
#[path = "pane_arms/app_tear_out_tile.rs"]
mod app_tear_out_tile;
#[path = "pane_arms/app_show_section.rs"]
mod app_show_section;
