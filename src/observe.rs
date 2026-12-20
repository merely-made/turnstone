use uuid::Uuid;

use crate::app::App;
use crate::content::NodeContent;
use crate::ui::Suggestion;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PlaceFacts {
    pub personae_root: String,
    pub moot: String,
    pub root: String,
    pub chat: String,
    pub default_channel: String,
    pub local_rendezvous: Vec<String>,
    pub members: usize,
    pub graph_nodes: usize,
    pub chat_messages: usize,
    pub group_frames_pending: usize,
    pub group_frames_refused: usize,
    pub parked_records: u64,
    pub readmitted_records: u64,
    pub evicted_records: u64,
    pub graph_digest: String,
    pub chat_digest: String,
    pub lanes: Vec<PlaceLaneFacts>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PlaceLaneFacts {
    pub name: String,
    pub syncing: bool,
    pub sync_rounds: u64,
    pub ops_received: u64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct KnotDocumentFacts {
    pub address: String,
    pub holder: Option<String>,
    pub status: String,
    pub derived_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retained_selection: Option<crate::producer_retention::KnotSelection>,
}

#[cfg(test)]
#[path = "observe/tests.rs"]
mod tests;

#[path = "observe/app_event_describe.rs"]
mod app_event_describe;
#[path = "observe/place_facts.rs"]
mod place_facts;
pub use place_facts::place_facts;
#[path = "observe/place_record.rs"]
mod place_record;
pub use place_record::place_record;
#[path = "observe/snapshot.rs"]
mod snapshot;
pub use snapshot::snapshot;
#[path = "observe/workbench_cells.rs"]
mod workbench_cells;
pub use workbench_cells::workbench_cells;
#[path = "observe/suggestion_line.rs"]
mod suggestion_line;
pub use suggestion_line::suggestion_line;
#[path = "observe/snapshot_2.rs"]
mod snapshot_2;
pub use snapshot_2::Snapshot;
#[path = "observe/source_capture_view.rs"]
mod source_capture_view;
pub use source_capture_view::SourceCaptureView;
#[path = "observe/focused_node.rs"]
mod focused_node;
pub use focused_node::FocusedNode;
#[path = "observe/omnibar_view.rs"]
mod omnibar_view;
pub use omnibar_view::OmnibarView;
#[path = "observe/document_find_view.rs"]
mod document_find_view;
pub use document_find_view::DocumentFindView;
#[path = "observe/document_capabilities_view.rs"]
mod document_capabilities_view;
pub use document_capabilities_view::DocumentCapabilitiesView;
#[path = "observe/user_agent_decision_view.rs"]
mod user_agent_decision_view;
pub use user_agent_decision_view::UserAgentDecisionView;
#[path = "observe/app_event.rs"]
mod app_event;
pub use app_event::AppEvent;
