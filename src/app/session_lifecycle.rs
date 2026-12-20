use std::path::PathBuf;

use cartography::canvas::Canvas;
use uuid::Uuid;

use crate::action::Effect;
use crate::content::ContentStates;
use crate::observe::AppEvent;
use crate::panes::{FrisketLayout, GraphId, PaneContent, SessionId};
use crate::session;
use crate::surface::FocusTarget;
use crate::ui::OmnibarState;

use super::App;

#[path = "session_lifecycle/app_adopt_session.rs"]
mod app_adopt_session;
#[path = "session_lifecycle/app_boot.rs"]
mod app_boot;
#[path = "session_lifecycle/app_fork_session_from.rs"]
mod app_fork_session_from;
#[path = "session_lifecycle/app_offer_place_prekey.rs"]
mod app_offer_place_prekey;
#[path = "session_lifecycle/app_refuse_session_adoption.rs"]
mod app_refuse_session_adoption;
