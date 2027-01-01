pub(crate) use crate::authoring_address::*;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use cambium::{
    AnyView, CompositionEvent, DomHandle, GenetAppRunner, GenetCtx, GenetElement, Key, KeyEvent,
    NamedKey, PointerClick, PointerEvent, PointerPhase, StyleRange, button, el, lens,
    styled_textarea,
};
use chirograph::{
    AdvertisedAction, CapabilityProfile, DerivedTextV1, EDITABLE_TEXT_SAVE_INTENT, EditableTextV1,
    InsertKnotClipV1, InsertKnotClipV2, IntentResult, KNOT_BLOCK_RUN_INTENT,
    KNOT_CLIP_INSERT_INTENT, KNOT_CLIP_INSERT_SCHEMA_V2, KNOT_TRANSCLUSION_RESOLVE_INTENT,
    KnotClipArtifactRoleV1, KnotClipArtifactV1, KnotClipFidelityV1, KnotClipObservedEdgeV1,
    KnotClipSelectorV1, KnotEffectV1, PresentationCapability, ProjectionSession, SaveTextV1,
};
use genet_scripted_dom::ScriptedDom;
use graphshell_client::{ResolvedContent, ResolvedPresentation, RetainedEndpointSession};
use inker::{
    ContentReport, DocumentSession, OutlineEntry, SessionButtonState, SessionClick, SessionEffect,
    SessionEngine, SessionError, SessionIme, SessionKey, SessionLink, SessionModifiers,
    SessionScrollKey, SessionSpawnRequest,
};
use knot_document::retained::KnotEditor;
use netrender::Scene;
use sceno::InstanceId;
use scenograph::{
    ProjectionInputBinding, PublicSourceRevision, RevisionEvidence, RuntimeSourceBinding,
    SourceBinding,
};

#[derive(Clone, Eq, PartialEq)]
pub struct KnotRuntimeWitness {
    base_token: Vec<u8>,
}

struct OpenedDocument {
    registration: u64,
    binding: DocumentBinding,
    events: Receiver<HubEvent>,
}

type ClipTicket = authoring_host::command::Ticket;
type ClipReply = (ClipTicket, Sender<(ClipTicket, KnotClipStatus)>);

enum HubCommand {
    Open {
        registration: u64,
        address: String,
        events: Sender<HubEvent>,
        reply: SyncSender<Result<(u64, DocumentBinding), String>>,
    },
    Save {
        registration: u64,
        base_token: Vec<u8>,
        source: String,
    },
    InsertClip {
        expected_base: Option<Vec<u8>>,
        address: String,
        clip: PendingClip,
        status: Arc<Mutex<KnotClipStatus>>,
        reply: Option<ClipReply>,
    },
    Effect {
        registration: u64,
        kind: KnotEffectKind,
        confirmed: bool,
    },
    Reload {
        registration: u64,
    },
    Unregister {
        registration: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KnotEffectKind {
    Resolve,
    Run,
}

#[derive(Clone)]
enum HubEvent {
    Remote(DocumentBinding),
    Intent(ProjectionIntentReceipt),
    Saved {
        source: String,
        binding: DocumentBinding,
    },
    Reloaded(DocumentBinding),
    Stale,
    Rejected(String),
    Revoked(String),
    Unavailable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProjectionIntentReceipt {
    target: InstanceId,
    intent: String,
    result: IntentResult,
}

struct Subscriber {
    address: String,
    events: Sender<HubEvent>,
}

pub(crate) struct KnotHub {
    review_wake: Wake,
    directory: Option<PathBuf>,
    evidence_root: Option<PathBuf>,
    effect_checkpoints: Option<knot::KnotEffectCheckpointIndex>,
    checkpoint_hooks: Mutex<Option<Arc<crate::document_versions::Bridge>>>,
    commands: HubSender,
    next_registration: AtomicU64,
}

#[derive(Clone)]
struct PendingClip {
    require_receipt: bool,
    source_url: String,
    title: Option<String>,
    selector: Option<String>,
    knot_body: String,
    selectors: Vec<KnotClipSelectorV1>,
    artifacts: Vec<KnotClipArtifactV1>,
    fidelity: Vec<KnotClipFidelityV1>,
    discovered_edges: Vec<KnotClipObservedEdgeV1>,
    signing: Option<Arc<ClipSigning>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KnotClipStatus {
    Ready,
    Sending,
    Saved,
    SavedWithoutCitation { revision: String },
    AppendPresent { revision: String },
    SavedWithoutContinuity { revision: String },
    Unconfirmed,
    Stale,
    Rejected(String),
}

#[derive(Clone)]
pub struct KnotClipHandle {
    expected_base: Option<Vec<u8>>,
    hub: Arc<KnotHub>,
    target: String,
    status: Arc<Mutex<KnotClipStatus>>,
    signing: Option<Arc<ClipSigning>>,
}

struct HostedEffects {
    policy: knot::KnotEffectPolicy,
}

struct HostedEvidence {
    root: PathBuf,
    max_artifact_bytes: u64,
}

enum HostedKnot {
    Directory { root: PathBuf },
}

pub(crate) type KnotVisits = Arc<Mutex<KnotVisitRegistry>>;

#[derive(Default)]
pub(crate) struct KnotVisitRegistry {
    notebooks: BTreeMap<String, std::sync::Weak<KnotHub>>,
    local_root: Option<[u8; 32]>,
    holders: std::collections::HashMap<[u8; 32], Arc<KnotHub>>,
}

pub struct KnotAuthoringEngine {
    hub: Option<Arc<KnotHub>>,
    visits: KnotVisits,
    publish_source: Option<crate::publish_service::PublishSource>,
    clip_target: Option<String>,
    auto_resolve: bool,
    auto_run: bool,
}

#[cfg(test)]
pub(crate) struct HubProbe {
    hub: Arc<KnotHub>,
    opened: OpenedDocument,
}

struct LivenessWatch {
    heard: Arc<Mutex<Instant>>,
    listeners: Arc<Mutex<Vec<Sender<HubEvent>>>>,
    stop: Arc<AtomicBool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AuthoringStatus {
    Current,
    Saving,
    Resolving,
    Running,
    Reloading,
    Stale,
    Rejected,
    Revoked,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum AuthoringRequest {
    OpenSavedCitation {
        address: String,
        expected_source: blake3::Hash,
    },
    JumpToCitation {
        id: String,
        expected_source: blake3::Hash,
    },
    Save,
    KeepVersion,
    ListVersions,
    SettleHistory {
        earlier: Option<usize>,
    },
    ChooseEvidence {
        id: String,
        keep: bool,
    },
    ChangeRelation {
        version: String,
        index: usize,
    },
    EditFrom {
        id: String,
    },
    OpenVersion {
        id: String,
        label: String,
    },
    CompareVersion {
        id: String,
    },
    Review(crate::document_review::Action),
    #[cfg(feature = "peers")]
    GroupVersion(group_versions::Action),
    RestoreVersion {
        id: String,
    },
    ReviewExport {
        id: String,
        kind: &'static str,
    },
    WriteExport {
        id: String,
    },
    ReleaseVersion {
        id: String,
    },
    Resolve,
    Run,
    Reload,
}

#[derive(Default)]
struct HistoryReview {
    kept_comparison: Option<String>,
    restore_guard: Option<String>,
    relations: Vec<crate::document_versions::relations::Difference>,
    export_review: Option<(&'static str, String, String)>,
}

struct AuthoringState {
    draft: knot::live_drafts::Draft,
    offer_wake: Option<Wake>,
    offer_warning: Option<String>,
    editor: KnotEditor,
    projection_target: InstanceId,
    last_intent: Option<ProjectionIntentReceipt>,
    status: AuthoringStatus,
    detail: String,
    requests: Vec<AuthoringRequest>,
    citations: Option<authoring_view::CitationSelection>,
    citation_inventory: std::cell::RefCell<CachedCitationInventory>,
    citation_context: Option<(knot::KnotClipCitationIndex, String)>,
    format: Option<knot_document::DocumentFormat>,
    checkpoint_enabled: bool,
    checkpoint_can_release: bool,
    checkpoint_status: Option<String>,
    kept_versions: Option<Vec<(String, String)>>,
    earlier_histories: Vec<(
        crate::document_versions::Candidate,
        Vec<(String, String)>,
    )>,
    lineage: Vec<String>,
    exchanged: Option<String>,
    offered: Vec<crate::document_versions::Offered>,
    opened_version: Option<(String, String, Vec<u8>, String)>,
    review: HistoryReview,
    petitions: crate::document_review::Panel,
    #[cfg(feature = "peers")]
    group_versions: group_versions::Panel,
    resolve_available: bool,
    run_available: bool,
    derived: Option<DerivedTextV1>,
    width: u32,
    height: u32,
}

type AuthoringView = Box<dyn AnyView<AuthoringState, (), GenetCtx, GenetElement>>;
type AuthoringRunner =
    GenetAppRunner<AuthoringState, fn(&AuthoringState) -> AuthoringView, AuthoringView, ()>;

pub struct KnotDocumentSession {
    clip_available: bool,
    hub: Arc<KnotHub>,
    registration: u64,
    address: String,
    visiting: bool,
    base_token: Vec<u8>,
    projection_input: Option<ProjectionInputBinding>,
    events: Receiver<HubEvent>,
    revision_refreshes: u64,
    dom: DomHandle,
    runner: AuthoringRunner,
    layout: crate::ui::RetainedLayout,
    scroll: crate::ui::PaneScroll,
    text_drag: Option<genet_scripted_dom::NodeId>,
    checkpoint: Option<authoring_checkpoints::AuthoringCheckpoints>,
}

#[path = "knot_authoring/authoring_citation_context.rs"]
mod authoring_citation_context;
mod document_parts;
mod live;
mod notebooks;
pub(crate) use notebooks::list_notebook;
use authoring_citation_context::CachedCitationInventory;
pub(crate) use document_parts::KnotPair;
#[path = "knot_authoring/authoring_checkpoints.rs"]
mod authoring_checkpoints;
#[cfg(feature = "peers")]
#[path = "knot_authoring/group_requests.rs"]
mod group_requests;
#[cfg(feature = "peers")]
#[path = "knot_authoring/group_versions.rs"]
mod group_versions;
#[path = "knot_authoring/review_view.rs"]
mod review_view;

#[cfg(test)]
#[path = "knot_authoring/tests.rs"]
mod tests;

#[path = "knot_authoring/knot_projection_input_binding.rs"]
mod knot_projection_input_binding;
#[path = "knot_authoring/knot_runtime_witness_matches_save_token.rs"]
mod knot_runtime_witness_matches_save_token;
use knot_projection_input_binding::knot_projection_input_binding;
#[path = "knot_authoring/knot_runtime_source_binding.rs"]
mod knot_runtime_source_binding;
use knot_runtime_source_binding::knot_runtime_source_binding;
#[path = "knot_authoring/clip_edition.rs"]
mod clip_edition;
pub use clip_edition::clip_edition;
#[path = "knot_authoring/clip_signing.rs"]
mod clip_signing;
pub use clip_signing::{ClipKeySource, ClipSigning, SignedClip};
#[path = "knot_authoring/clip_sharing.rs"]
mod clip_sharing;
pub use clip_sharing::{ClipOnline, SharedClip, share_clip, share_clip_for};
#[path = "knot_authoring/folder_sharing.rs"]
mod folder_sharing;
pub use folder_sharing::{share_folder, share_made};
#[path = "knot_authoring/key_cards.rs"]
mod key_cards;
pub use key_cards::{CARD_EXTENSION, ForPeople, KeyCard, ReaderKeys, add_card};
#[path = "knot_authoring/clip_knot_body.rs"]
mod clip_knot_body;
#[path = "knot_authoring/knot_clip_handle_same_admission.rs"]
mod knot_clip_handle_same_admission;
#[path = "knot_authoring/knot_clip_status_label.rs"]
mod knot_clip_status_label;
#[path = "knot_authoring/projection_intent_receipt_result_word.rs"]
mod projection_intent_receipt_result_word;
use clip_knot_body::clip_knot_body;
#[path = "knot_authoring/clip_selectors.rs"]
mod clip_selectors;
use clip_selectors::clip_selectors;
#[path = "knot_authoring/json_path.rs"]
mod json_path;
use json_path::json_path;
#[path = "knot_authoring/effect_mode.rs"]
mod effect_mode;
#[path = "knot_authoring/impl_session_engine_scene_for.rs"]
mod impl_session_engine_scene_for;
#[path = "knot_authoring/knot_authoring_engine_from_env.rs"]
mod knot_authoring_engine_from_env;
#[path = "knot_authoring/knot_hub_host.rs"]
mod knot_hub_host;
#[path = "knot_authoring/knot_visit_registry_set_local_root.rs"]
mod knot_visit_registry_set_local_root;
use effect_mode::effect_mode;
#[path = "knot_authoring/reject_nested_evidence_root.rs"]
mod reject_nested_evidence_root;
use reject_nested_evidence_root::reject_nested_evidence_root;
#[path = "knot_authoring/normalized_absolute.rs"]
mod normalized_absolute;
use normalized_absolute::normalized_absolute;
#[path = "knot_authoring/env_integer.rs"]
mod env_integer;
use env_integer::env_integer;
#[path = "knot_authoring/effect_mode_value.rs"]
mod effect_mode_value;
use effect_mode_value::effect_mode_value;
#[path = "knot_authoring/split_list.rs"]
mod split_list;
use split_list::split_list;
#[path = "knot_authoring/visit_holder.rs"]
mod visit_holder;
pub(crate) use visit_holder::visit_holder;
#[path = "knot_authoring/hub_probe_open.rs"]
#[cfg(test)]
mod hub_probe_open;
#[path = "knot_authoring/address_matches.rs"]
mod address_matches;
use address_matches::address_matches;
#[path = "knot_authoring/run_hub.rs"]
mod run_hub;
use run_hub::run_hub;
#[path = "knot_authoring/visit_liveness_budget.rs"]
mod visit_liveness_budget;
use visit_liveness_budget::visit_liveness_budget;
#[path = "knot_authoring/ensure_binding.rs"]
mod ensure_binding;
#[path = "knot_authoring/impl_drop_for_liveness_watch.rs"]
mod impl_drop_for_liveness_watch;
#[path = "knot_authoring/liveness_watch_start.rs"]
mod liveness_watch_start;
use ensure_binding::ensure_binding;
#[path = "knot_authoring/resolve_binding.rs"]
mod resolve_binding;
use resolve_binding::resolve_binding;
#[path = "knot_authoring/binding_from_presentation.rs"]
mod binding_from_presentation;
use binding_from_presentation::binding_from_presentation;
#[path = "knot_authoring/save_from_subscriber.rs"]
mod save_from_subscriber;
use save_from_subscriber::save_from_subscriber;
#[path = "knot_authoring/insert_clip.rs"]
mod insert_clip;
use insert_clip::insert_clip;
#[path = "knot_authoring/invoke_effect.rs"]
mod invoke_effect;
use invoke_effect::invoke_effect;
#[path = "knot_authoring/reload_subscriber.rs"]
mod reload_subscriber;
use reload_subscriber::reload_subscriber;
#[path = "knot_authoring/refresh_subscribers.rs"]
mod refresh_subscribers;
use refresh_subscribers::refresh_subscribers;
#[path = "knot_authoring/broadcast.rs"]
mod broadcast;
use broadcast::broadcast;
#[path = "knot_authoring/lost.rs"]
mod lost;
use lost::lost;
#[path = "knot_authoring/send_event.rs"]
mod send_event;
use send_event::send_event;
#[path = "knot_authoring/authoring_view.rs"]
mod authoring_view;
use authoring_view::authoring_view;
#[path = "knot_authoring/derived_status.rs"]
mod derived_status;
use derived_status::derived_status;
#[path = "knot_authoring/derived_status_at.rs"]
mod derived_status_at;
use derived_status_at::derived_status_at;
#[path = "knot_authoring/format_cache_age.rs"]
mod format_cache_age;
use format_cache_age::format_cache_age;
#[path = "knot_authoring/cambium_key.rs"]
mod cambium_key;
#[path = "knot_authoring/impl_drop_for_knot_document_session.rs"]
mod impl_drop_for_knot_document_session;
#[path = "knot_authoring/knot_document_session_invoke_effect.rs"]
mod knot_document_session_invoke_effect;
#[path = "knot_authoring/knot_document_session_pointer_event.rs"]
mod knot_document_session_pointer_event;
use cambium_key::cambium_key;
#[path = "knot_authoring/engine_id.rs"]
mod engine_id;
#[path = "knot_authoring/impl_document_session_scene_for.rs"]
mod impl_document_session_scene_for;
pub use engine_id::ENGINE_ID;
#[path = "knot_authoring/default_max_source_bytes.rs"]
mod default_max_source_bytes;
use default_max_source_bytes::DEFAULT_MAX_SOURCE_BYTES;
#[path = "knot_authoring/default_effect_max_depth.rs"]
mod default_effect_max_depth;
use default_effect_max_depth::DEFAULT_EFFECT_MAX_DEPTH;
#[path = "knot_authoring/default_effect_max_ops.rs"]
mod default_effect_max_ops;
use default_effect_max_ops::DEFAULT_EFFECT_MAX_OPS;
#[path = "knot_authoring/poll_interval.rs"]
mod poll_interval;
use poll_interval::POLL_INTERVAL;
#[path = "knot_authoring/visit_liveness_limit.rs"]
mod visit_liveness_limit;
pub(crate) use visit_liveness_limit::VISIT_LIVENESS_BUDGET;
#[path = "knot_authoring/liveness_tick.rs"]
mod liveness_tick;
use liveness_tick::LIVENESS_TICK;
#[path = "knot_authoring/knot_projection_authority.rs"]
mod knot_projection_authority;
use knot_projection_authority::KNOT_PROJECTION_AUTHORITY;
#[path = "knot_authoring/knot_projection_domain.rs"]
mod knot_projection_domain;
use knot_projection_domain::KNOT_PROJECTION_DOMAIN;
#[path = "knot_authoring/knot_sheet.rs"]
mod knot_sheet;
pub(crate) use knot_sheet::KNOT_SHEET;
#[path = "knot_authoring/wake.rs"]
mod wake;
use wake::Wake;
#[path = "knot_authoring/document_binding.rs"]
mod document_binding;
use document_binding::DocumentBinding;

#[path = "knot_authoring/lazy_hub.rs"]
mod lazy_hub;
use lazy_hub::HubSender;
