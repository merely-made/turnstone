use std::path::PathBuf;

use cartography::canvas::Canvas;

use crate::content::ContentStates;
use crate::panes::{FrisketLayout, GraphId, SessionId};
use crate::surface::FocusTarget;
use crate::ui::OmnibarState;

use super::App;

#[cfg(test)]
fn fixture_identity(
    data_root: &std::path::Path,
) -> Option<std::sync::Arc<crate::identity::RootIdentity>> {
    let seed = blake3::derive_key(
        "turnstone fixture identity v1",
        data_root.to_string_lossy().as_bytes(),
    );
    Some(std::sync::Arc::new(
        crate::identity::RootIdentity::from_seed(seed),
    ))
}

#[cfg(not(test))]
fn fixture_identity(
    _data_root: &std::path::Path,
) -> Option<std::sync::Arc<crate::identity::RootIdentity>> {
    None
}

impl App {
    fn isolated(data_root: PathBuf) -> Self {
        let identity = fixture_identity(&data_root);
        let root = identity
            .as_deref()
            .map(|identity| identity::IdentityProvider::master_public_key(identity).to_bytes());
        let session_id = SessionId::new();
        let graph_id = GraphId::from_uuid(*session_id.as_uuid());
        let mut frisket = FrisketLayout::default();
        frisket.retag_graph_bound(graph_id);
        kernel::graph::set_captured_delta_hook(None);
        let journal = crate::host_journal::shared_journal();
        let mut graph_runtimes = super::GraphRuntimePool::with_journal(
            graph_id,
            Some(session_id),
            Canvas::new(),
            journal.clone(),
        );
        graph_runtimes.adopt_graph(
            kernel::graph::Graph::new(),
            crate::session_persistence::SessionPersistence::writable(
                crate::session::session_dir(&data_root, session_id),
                None,
            )
            .expect("isolated fixture owns its session writer"),
        );
        let behavior_binding = graph_runtimes
            .get(graph_id)
            .and_then(|runtime| runtime.origin());
        Self {
            project: crate::application::Application::stock().expect("invalid Turnstone application"),
            watches: servitor::WatchTable::new(),
            app_watches: servitor::WatchTable::new(),
            events_seen: 0,
            events_base: 0,
            draining: false,
            time_watches: servitor::TimeWatchTable::new(),
            deadbands: servitor::DeadbandTable::new(),
            now_ms: None,
            behavior_cursor: 0,
            cascade_budget: servitor::cascade::CascadeBudget::DEFAULT.rounds(),
            graph_runtimes,
            graph_views: super::GraphPaneViews::default(),
            forme_runtimes: super::FormeRuntimePool::default(),
            pane_context: crate::panes::ContextIndex::default(),
            omnibar: OmnibarState::default(),
            history_page: Default::default(),
            sheet: None,
            shared_difference: None,
            communities: Vec::new(),
            community_news: Vec::new(),
            reading: Default::default(),
            command_choices: cambium::CommandChoices::default(),
            document_find: crate::document_find::DocumentFindState::default(),
            user_agent_decision: crate::user_agent_decision::UserAgentDecisionState::default(),
            frame_timings: crate::frame_timing::FrameTimings::default(),
            map_theme: Default::default(),
            diagnostic_inspection: None,
            shell: crate::shell_services::ShellServices::default(),
            personal: crate::controls::personal::Personal::open(&data_root),
            data_root,
            sessions: crate::session::manifest_store::ManifestStore::new(),
            session_id,
            content: ContentStates::default(),
            source_captures: Default::default(),
            source_capture_generation: uuid::Uuid::new_v4(),
            identity_inspections: Default::default(),
            saved_sources: Default::default(),
            research: Default::default(),
            document_versions: Default::default(),
            research_search: Default::default(),
            saved_readers: Default::default(),
            research_clip_readers: Default::default(),
            engine_inventory: Vec::new(),
            engine_enablement: Default::default(),
            packs: None,
            mods: None,
            feeds: crate::feed::FeedSubscriptions::default(),
            redshank: crate::redshank_host::RedshankHost::default(),
            redshank_members: std::collections::BTreeMap::new(),
            place: crate::place::PlaceState::default(),
            pending_place_artifact: None,
            next_place_generation: 0,
            next_place_request: 0,
            catalogue_open: None,
            next_smolweb_submission: 0,
            active_smolweb_submission: None,
            micron_submission_sources: std::collections::HashMap::new(),
            focus: FocusTarget::Graph(crate::panes::PaneId(0)),
            link_preview: None,
            page_askers: Default::default(),
            page_windows: Default::default(),
            zoom_follow: Default::default(),
            page_media_status: None,
            frisket,
            history: backstep::nav::History::new(""),
            active_pane: None,
            browser: crate::session::browser_node_state::BrowserNodeStates::new(),
            filter: Default::default(),
            filter_lists: Default::default(),
            network: Default::default(),
            physics_refusal: None,
            maximized: None,
            window_count: 1,
            viewport: crate::app::DEFAULT_VIEWPORT,
            lenses: Vec::new(),
            primary_blueprint: None,
            lens_blueprints: Vec::new(),
            roster_tab: 0,
            removed: Vec::new(),
            removed_in: None,
            recall: Vec::new(),
            recall_query: String::new(),
            page_search: Default::default(),
            trash: Vec::new(),
            pending_install: None,
            denizens: root.map_or_else(
                crate::denizen::Denizens::pending,
                crate::denizen::Denizens::new,
            ),
            resident_runs: crate::resident_runs::ResidentRuns::default(),
            resident_changes: None,
            resident_run_error: None,
            resident_run_effect_policy: crate::resident_runs::ExternalEffectPolicy::default(),
            resident_run_limits: servitor::RunLimits {
                decisions: crate::denizen::RUN_BUDGET as u64,
                tool_calls: 0,
                tokens: 0,
                elapsed_ms: 30_000,
                consecutive_failures: 1,
            },
            resident_run_storage_limits: crate::resident_runs::StorageLimits::default(),
            gemini_identities: crate::gemini_identity::GeminiIdentityBindings::default(),
            identity,
            journal,
            behavior_binding,
            behavior_refusal: None,
            next_pane_id: 1,
            section_reveal: None,
            shown_site: None,
            events: Vec::new(),
            knot_documents: Vec::new(),
        }
    }

    pub(crate) fn projection_fixture() -> Self {
        use kernel::geometry::PortablePoint;
        use kernel::graph::Graph;
        use kernel::graph::RelationClaim;
        use kernel::graph::apply::{add_node, assert_relation};
        use mere::profile::core::ids as core_ids;

        let mut app = Self::isolated(std::env::temp_dir().join("turnstone-graphshell-g3"));
        let mut graph = Graph::new();
        let notes = add_node(
            &mut graph,
            Some(uuid::Uuid::from_u128(0x101)),
            "mere://field-notes".to_string(),
            PortablePoint::zero(),
        );
        let radios = add_node(
            &mut graph,
            Some(uuid::Uuid::from_u128(0x102)),
            "mere://radio-map".to_string(),
            PortablePoint::zero(),
        );
        let harmony = add_node(
            &mut graph,
            Some(uuid::Uuid::from_u128(0x103)),
            "mere://harmony-map".to_string(),
            PortablePoint::zero(),
        );
        let relation = || RelationClaim::of(core_ids::REL_HYPERLINK);
        let _ = assert_relation(&mut graph, notes, radios, relation());
        let _ = assert_relation(&mut graph, notes, harmony, relation());
        app.graph_runtimes.set_graph(graph);
        app.bind_behavior_journal().expect("fixture graph binding");
        let _ = app
            .graph_runtimes
            .set_node_title_for(uuid::Uuid::from_u128(0x101), "Field notes".into());
        let _ = app
            .graph_runtimes
            .set_node_title_for(uuid::Uuid::from_u128(0x102), "Radio map".into());
        let _ = app
            .graph_runtimes
            .set_node_title_for(uuid::Uuid::from_u128(0x103), "Harmony map".into());
        app
    }

    #[cfg(test)]
    pub(crate) fn test_stub() -> Self {
        Self::test_stub_at(std::env::temp_dir().join("turnstone-app-test"))
    }

    #[cfg(test)]
    pub(crate) fn test_stub_at(data_root: PathBuf) -> Self {
        let mut app = Self::isolated(data_root);
        app.engine_inventory = crate::shell::project_engine_inventory(
            &crate::shell::standard_content_engines(),
            &inker::SurfaceEngineRegistry::new(),
        );
        app
    }
}
