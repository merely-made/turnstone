use crate::action::{Effect, Update};
use crate::browse;
use crate::observe::AppEvent;

use super::App;

#[path = "updates/app_apply_update.rs"]
mod app_apply_update;
#[path = "updates/app_update_gemini_certificate_changed.rs"]
mod app_update_gemini_certificate_changed;
#[path = "updates/app_update_place_invited.rs"]
mod app_update_place_invited;
#[path = "updates/app_update_saved_sources_loaded.rs"]
mod app_update_saved_sources_loaded;
