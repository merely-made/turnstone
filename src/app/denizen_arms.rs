use std::time::Instant;
use uuid::Uuid;

use crate::action::{Action, Effect};
use crate::observe::AppEvent;
use crate::surface::FocusTarget;
use crate::ui::OmnibarState;

use super::App;

#[path = "denizen_arms/app_lower_behavior_actions.rs"]
mod app_lower_behavior_actions;
#[path = "denizen_arms/app_run_denizen_for_cascade.rs"]
mod app_run_denizen_for_cascade;
