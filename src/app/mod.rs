use std::collections::HashMap;
use std::path::PathBuf;

use crate::panes::{
    ContextIndex, FrisketLayout, GraphId, InsertSide, PaneContent, PaneContext, PaneId, PaneNode,
    SourceSelector, SpaceBlueprint, SpaceId,
};
use crate::shell_services::{ContextSnapshot, ShellChromeConfig, ShellServices};
use crate::ui::{OmnibarState, Suggestion, normalize_address};

use crate::action::{Action, Effect, SpaceRef, Update};
use crate::content::ContentStates;
use crate::observe::AppEvent;
use crate::surface::FocusTarget;
use crate::{browse, session};

pub(crate) mod collections;
mod activity;
mod control_request;
mod files;
mod filtering;
pub(crate) mod not_shown;
pub(crate) mod sites;
pub(crate) use node_arms::{PAGE_ZOOM_LADDER, ZoomReading, ZoomSubject, next_page_zoom};
mod command_pack_arms;
mod let_in_arms;
mod contributed_pane_arms;
mod document_find_arms;
mod fold_arms;
mod journal_origin;
#[cfg(test)]
mod journal_origin_tests;
mod linked_query_arms;
mod mod_project_arms;
mod physics_arms;
#[cfg(test)]
mod r1_source_keep_tests;
#[cfg(test)]
mod r2_saved_source_tests;
mod research_clip_arms;
mod research_compare_arms;
mod research_compare_rows;
pub(crate) mod research_note_arms;
#[cfg(feature = "authoring")]
pub(crate) mod notebook;
mod research_record_commit;
mod research_record_completion;
mod research_record_index;
mod research_record_open;
pub(crate) mod research_record_owner;
mod research_record_response_check;
mod research_record_scope;
mod research_search_arms;
mod research_search_rows;
mod research_search_scenario;
pub(crate) mod research_search_state;
#[cfg(test)]
mod research_search_tests;
mod research_search_values;
mod research_structured_arms;
mod research_structured_rows;
pub(crate) mod research_structured_state;
#[cfg(test)]
mod research_structured_tests;
#[cfg(test)]
mod resident_admission_tests;
mod resident_graph_arms;
#[cfg(test)]
mod resident_run_tests;
mod runtime_pool;
mod saved_source_arms;
#[cfg(test)]
pub(crate) mod scale_tests;
mod scene_arms;
#[cfg(test)]
mod scene_tests;
mod settings_pane_record;
mod source_capture_arms;
#[cfg(test)]
mod source_capture_persistence_tests;
mod user_agent_decision_arms;

pub(crate) use runtime_pool::{Settled, pages_since};
pub use runtime_pool::{
    FormeRuntime, FormeRuntimeKey, FormeRuntimePool, GraphPaneViews, GraphRuntime, GraphRuntimePool,
};

pub const DEFAULT_VIEWPORT: (f32, f32) = (1280.0, 800.0);

pub const PAGE_ZOOM_DEFAULT: f32 = 1.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingPlaceArtifact {
    pub generation: u64,
    pub path: String,
    pub moot: crate::place::PlaceId,
}

pub struct App {
    pub(crate) project: crate::application::Application,
    pub graph_runtimes: GraphRuntimePool,
    pub graph_views: GraphPaneViews,
    pub forme_runtimes: FormeRuntimePool,
    pub pane_context: ContextIndex,
    pub omnibar: OmnibarState,
    pub history_page: crate::history_page::HistoryPageState,
    pub(crate) sheet: Option<sheet::Sheet>,
    pub(crate) shared_difference: Option<crate::panes::SessionId>,
    pub(crate) communities: Vec<crate::communities::Listed>,
    pub(crate) community_news: Vec<(crate::communities::Event, crate::place::PlaceId)>,
    pub reading: crate::reading_view::ReadingState,
    pub(crate) command_choices: cambium::CommandChoices,
    pub document_find: crate::document_find::DocumentFindState,
    pub user_agent_decision: crate::user_agent_decision::UserAgentDecisionState,
    pub frame_timings: crate::frame_timing::FrameTimings,
    pub(crate) map_theme: crate::map_theme::MapThemeCache,
    pub diagnostic_inspection: Option<Result<apparatus_core::Inspection, String>>,
    shell: ShellServices,
    pub data_root: PathBuf,
    pub(crate) personal: crate::controls::personal::Personal,
    pub sessions: crate::session::manifest_store::ManifestStore,
    pub session_id: crate::panes::SessionId,
    pub content: ContentStates,
    pub source_captures: HashMap<uuid::Uuid, crate::source_capture::CaptureAttempt>,
    pub(crate) source_capture_generation: uuid::Uuid,
    pub(crate) identity_inspections:
        HashMap<(PaneId, uuid::Uuid), crate::identity_inspection::Report>,
    pub(crate) saved_sources: saved_source_arms::SavedSourcesState,
    pub(crate) research: crate::research::Bridge,
    pub(crate) document_versions: crate::document_versions::Bridge,
    pub(crate) research_search: research_search_state::State,
    pub(crate) saved_readers: HashMap<uuid::Uuid, saved_source_arms::SavedReader>,
    pub(crate) research_clip_readers: HashMap<uuid::Uuid, crate::research::ClipReader>,
    pub engine_inventory: Vec<crate::content::EngineDescriptor>,
    pub(crate) engine_enablement: crate::engine_enablement::EngineEnableSet,
    pub(crate) packs: Option<std::sync::Arc<crate::command_packs::PackHost>>,
    pub(crate) mods: Option<std::sync::Arc<crate::mod_projects::ModProjectHost>>,
    pub feeds: crate::feed::FeedSubscriptions,
    pub redshank: crate::redshank_host::RedshankHost,
    pub redshank_members: std::collections::BTreeMap<redshank_model::ItemId, uuid::Uuid>,
    pub place: crate::place::PlaceState,
    pub(crate) next_place_generation: u64,
    pub(crate) pending_place_artifact: Option<PendingPlaceArtifact>,
    pub(crate) next_place_request: u64,
    catalogue_open: Option<(u64, command_invocation::Observation)>,
    pub(crate) next_smolweb_submission: u64,
    pub(crate) active_smolweb_submission: Option<u64>,
    pub(crate) micron_submission_sources: HashMap<u64, (uuid::Uuid, String, String)>,
    pub focus: FocusTarget,
    pub link_preview: Option<String>,
    pub(crate) page_askers: crate::page_askers::PageAskers,
    pub(crate) page_windows: crate::page_storage::PageWindows,
    pub(crate) zoom_follow: node_arms::ZoomFollow,
    pub(crate) page_media_status:
        Option<(uuid::Uuid, String, Option<crate::action::PageMediaCommand>)>,
    pub frisket: FrisketLayout,
    pub history: backstep::nav::History,
    pub active_pane: Option<PaneId>,
    pub browser: crate::session::browser_node_state::BrowserNodeStates,
    pub(crate) filter: std::sync::Arc<fetch::ListFilter>,
    filter_lists: std::sync::Arc<crate::filter_lists::Choices>,
    pub(crate) network: std::sync::Arc<fetch::Network>,
    physics_refusal: Option<(GraphId, cartography::canvas::OverlayRefusal)>,
    pub maximized: Option<PaneId>,
    pub window_count: usize,
    pub viewport: (f32, f32),
    pub lenses: Vec<Option<FrisketLayout>>,
    pub(crate) primary_blueprint: Option<SpaceBlueprint>,
    pub(crate) lens_blueprints: Vec<Option<SpaceBlueprint>>,
    pub roster_tab: usize,
    pub removed: Vec<crate::action::RemovedRecord>,
    pub(crate) removed_in: Option<std::path::PathBuf>,
    pub recall: Vec<crate::action::RecallHit>,
    pub recall_query: String,
    pub(crate) page_search: crate::ui::PageSearch,
    pub pending_install: Option<crate::denizen::PendingInstall>,
    pub denizens: crate::denizen::Denizens,
    pub resident_runs: crate::resident_runs::ResidentRuns,
    /// Which nodes each script or component changed, in this session's folder.
    pub(crate) resident_changes: Option<command_packs::RunLog>,
    pub resident_run_error: Option<String>,
    pub resident_run_effect_policy: crate::resident_runs::ExternalEffectPolicy,
    pub resident_run_limits: servitor::RunLimits,
    pub resident_run_storage_limits: crate::resident_runs::StorageLimits,
    pub identity: Option<std::sync::Arc<crate::identity::RootIdentity>>,
    pub gemini_identities: crate::gemini_identity::GeminiIdentityBindings,
    pub journal: crate::host_journal::SharedJournal,
    pub(crate) behavior_binding: Option<crate::host_journal::RuntimeOrigin>,
    pub(crate) behavior_refusal: Option<String>,
    pub watches: servitor::WatchTable,

    pub app_watches: servitor::WatchTable,
    events_seen: usize,
    events_base: u64,
    pub(crate) draining: bool,
    pub time_watches: servitor::TimeWatchTable,
    pub deadbands: servitor::DeadbandTable,
    pub now_ms: Option<u64>,
    pub behavior_cursor: u64,
    pub cascade_budget: u32,
    pub trash: Vec<pandect::GraphSessionManifest>,
    pub(crate) next_pane_id: u64,
    section_reveal: Option<(crate::panes::PaneId, &'static str)>,
    shown_site: Option<String>,
    events: Vec<AppEvent>,
    knot_documents: Vec<crate::observe::KnotDocumentFacts>,
}

mod denizen_arms;
mod feed_arms;
mod gemini_login;
mod fixtures;
mod history_page_arms;
mod node_arms;

mod command_invocation;
mod omnibar_arms;
mod outer_workspace_arms;
mod palette;
mod pane_arms;
mod redshank_arms;
mod session_lifecycle;
mod community_arms;
mod shared_session_arms;
#[cfg(test)]
mod session_persistence_tests;
#[cfg(test)]
mod surface_control_tests;
mod tile_arms;
mod updates;
mod workspace_stations;

#[cfg(test)]
mod tests;

#[path = "page_zoom_percent.rs"]
mod page_zoom_percent;
pub use page_zoom_percent::page_zoom_percent;
#[path = "page_zoom_display.rs"]
mod page_zoom_display;
pub use page_zoom_display::page_zoom_display;
#[path = "canonical_viewer_override.rs"]
mod canonical_viewer_override;
use canonical_viewer_override::canonical_viewer_override;
#[path = "focused_caption.rs"]
mod focused_caption;
pub use focused_caption::focused_caption;
#[path = "navigation_caption.rs"]
mod navigation_caption;
pub(crate) use navigation_caption::navigation_caption;
#[path = "pane_label.rs"]
mod pane_label;
mod window_title;
use pane_label::pane_label;
#[path = "app_graph_pane_frame.rs"]
mod app_graph_pane_frame;
pub(crate) use app_graph_pane_frame::node_texture_key;
#[path = "app_shell_chrome_config.rs"]
mod app_shell_chrome_config;
#[path = "app_write_note.rs"]
mod app_write_note;

mod catalogue;

pub(crate) mod sheet;
