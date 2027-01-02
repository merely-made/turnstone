pub use crate::app::research_search_state::Command as ResearchSearchAction;
pub use crate::app::research_structured_state::Command as ResearchStructuredAction;
mod command_metadata;
#[path = "action/mod_project_action.rs"]
mod mod_project_action;
pub use mod_project_action::ModProjectAction;
#[path = "action/people_command.rs"]
mod people_command;
pub use people_command::PeopleCommand;
pub(crate) use command_metadata::command_metadata;

use crate::panes::{PaneKindId, PaneSource};
use cartography::canvas::controls::CanvasCommand;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageMediaCommand { MarkIn, MarkOut, Send, Cancel }

/// A page, and the view of it whose zoom changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageZoomTarget {
    pub member: uuid::Uuid,
    pub session: uuid::Uuid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageZoomAsk {
    In,
    Out,
    Reset,
    /// A step of the zoom ladder, counted from the smallest.
    To(usize),
}

pub type SettingsPaneRecordIntent = (
    crate::panes::PaneId,
    uuid::Uuid,
    uuid::Uuid,
    crate::panes::PaneConfig,
    crate::panes::PaneViewState,
);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StoredSourceDocument {
    pub raw_manifest: String,
    pub annotation_manifest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchedPage {
    pub status: Option<u16>,
    pub content_type: Option<String>,
    pub content_disposition: Option<String>,
    pub bytes: Vec<u8>,
    pub body: String,
    pub http_response: Option<document_session_api::HttpDocumentResponse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredDownload {
    pub content: kernel::graph::ContentHash,
    pub destination: String,
    pub byte_size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmolwebSubmissionReceipt {
    Success(FetchedPage),
    Redirect(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecallHit {
    pub url: String,
    pub title: Option<String>,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemovedRecord {
    pub node_id: uuid::Uuid,
    pub url: String,
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub deleted_at_ms: u64,
    pub nested: Option<String>,
    pub facets: Option<serde_json::Value>,
}

#[path = "action/impl_std_fmt_debug_for_sensitive.rs"]
mod impl_std_fmt_debug_for_sensitive;
#[path = "action/palette_actions.rs"]
mod palette_actions;
#[path = "action/sensitive_string_new.rs"]
mod sensitive_string_new;
pub use palette_actions::palette_actions;
#[path = "action/action_canvas_verb.rs"]
mod action_canvas_verb;
#[path = "action/shared_command_id.rs"]
mod shared_command_id;
pub use shared_command_id::{placement_id, shared_command_id};
#[path = "action/shared_label.rs"]
mod shared_label;
use shared_label::shared_label;
#[path = "action/shared.rs"]
mod shared;
use shared::shared;
#[path = "action/fetched_page_text.rs"]
mod fetched_page_text;
#[path = "action/impl_std_fmt_debug_for_micron.rs"]
mod impl_std_fmt_debug_for_micron;
#[path = "action/sensitive_string.rs"]
mod sensitive_string;
pub use sensitive_string::SensitiveString;
#[path = "action/space_ref.rs"]
mod space_ref;
pub use space_ref::SpaceRef;
#[path = "action/document_find_direction.rs"]
mod document_find_direction;
pub use document_find_direction::DocumentFindDirection;
#[path = "action/document_find_match.rs"]
mod document_find_match;
pub use document_find_match::DocumentFindMatch;
#[path = "action/document_find_model.rs"]
mod document_find_model;
pub use document_find_model::DocumentFindModel;
#[path = "action/place_artifact_kind.rs"]
mod place_artifact_kind;
pub use place_artifact_kind::PlaceArtifactKind;
#[path = "action/action.rs"]
mod action;
pub use action::Action;
#[path = "action/wb_axis.rs"]
mod wb_axis;
pub use wb_axis::WbAxis;
#[path = "action/content_control.rs"]
mod content_control;
pub use content_control::ContentControl;
#[path = "action/effect.rs"]
mod effect;
pub use effect::Effect;
#[path = "action/micron_submission.rs"]
mod micron_submission;
pub use micron_submission::MicronSubmission;
#[path = "action/update.rs"]
mod update;
pub use update::Update;
