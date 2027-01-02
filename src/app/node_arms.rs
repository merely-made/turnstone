use uuid::Uuid;

use crate::action::{Action, Effect};
use crate::observe::AppEvent;
use crate::panes::PaneContent;
use crate::shell_services::{EntryPrivacy, ShellInput, ShellIntent, ShellOutcome};
use crate::surface::FocusTarget;
use crate::ui::{OmnibarState, Suggestion, normalize_address};

use super::App;

pub(crate) use crate::controls::page_zoom::{PAGE_ZOOM_LADDER, next_page_zoom};
use crate::controls::page_zoom::PAGE_ZOOM_RUNG_EPSILON;

#[cfg(test)]
#[path = "node_arms/tests.rs"]
mod tests;

#[path = "node_arms/micron_field_editor_value.rs"]
mod micron_field_editor_value;
use micron_field_editor_value::micron_field_editor_value;
#[path = "node_arms/smolweb_query_url.rs"]
mod smolweb_query_url;
pub(crate) use smolweb_query_url::smolweb_query_url;
#[path = "node_arms/app_browser_command_target.rs"]
mod app_browser_command_target;
#[path = "node_arms/app_commit_gemini_identity.rs"]
mod app_commit_gemini_identity;
#[path = "node_arms/app_commit_omnibar.rs"]
mod app_commit_omnibar;
#[path = "node_arms/app_compose_focused_micron_form.rs"]
mod app_compose_focused_micron_form;
#[path = "node_arms/app_refuse_unzoomable.rs"]
mod app_refuse_unzoomable;
#[path = "node_arms/page_zoom.rs"]
mod page_zoom;
pub(crate) use page_zoom::{ZoomFollow, ZoomReading, ZoomSubject};
#[path = "node_arms/app_set_layout_strategy.rs"]
mod app_set_layout_strategy;
