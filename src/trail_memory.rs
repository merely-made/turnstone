use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use armillary::{ActorHandle, Emitter, Wake, spawn_named};
use eidetic::Backend as _;
use eidetic::{
    BrowsingMemory, BrowsingTrace, PageRef, PageTextStore, PageTexts, TraceEvent, TraceTransition,
    bootstrap_browsing_schema,
};
use eidetic_search::recall_mint::{MintObserver, MintPhase, MintedRecall, canonical_sources};
use muniment::FjallStore;

use crate::action::{RecallHit, StoredSourceDocument, Update};
mod identity;
mod kept_document_read;
mod kept_validation;
mod peer_edition;
pub(crate) mod record_actor;
#[cfg(test)]
#[path = "trail_memory/research_compare_tests.rs"]
mod research_compare_tests;
#[cfg(test)]
#[path = "trail_memory/research_search_tests.rs"]
mod research_search_tests;
mod saved_sources;
mod sealed_capture;
pub(crate) use kept_document_read::KeptDocumentRead;
pub use kept_validation::{Command as ValidationCommand, EvidenceRequest, ValidationRequest};
mod sealed_record_receipts;
mod sealed_records;
mod sealed_result_receipts;
mod structured_bounded_store;
#[cfg(test)]
#[path = "trail_memory/structured_owner_tests.rs"]
mod structured_owner_tests;
mod worker_capture_ops;
mod worker_open_sealed;
mod worker_read_saved_source;
mod worker_research_snapshot;
mod worker_research_source;

const SEGMENT_SIZE: usize = 32;

pub use eidetic_search::recall_mint::{RecallConfig, RecallSource};

#[derive(Clone)]
pub struct SourceCustody {
    pub sealer: std::sync::Arc<dyn eidetic::PayloadSealer + Send + Sync>,
    pub epoch: std::sync::Arc<dyn Fn() -> Option<u64> + Send + Sync>,
}

#[cfg(test)]
#[path = "trail_memory/custody_test_fixture.rs"]
pub(crate) mod custody_test_fixture;

mod linked_query;

pub enum TrailCommand {
    LinkedQuery(crate::linked_queries::OwnerRequest),
    CheckKeptSignature(Box<crate::kept_signature::Request>),
    ValidateKeptSource(Box<ValidationCommand>),
    InspectKeptIdentity(crate::identity_inspection::SourceRequest),
    StoreKeptIdentityDocument {
        request: crate::identity_inspection::SourceRequest,
        evidence: crate::identity_inspection::AcquiredDocument,
        reply: std::sync::mpsc::SyncSender<Result<(), String>>,
    },
    ReopenNeighborhood(Box<crate::swatch_pane::NeighborhoodRead>),
    ResearchRecords(record_actor::Command),
    SetCustody(Option<SourceCustody>),
    CustodyReady(std::sync::mpsc::SyncSender<()>),
    LoadSavedSources {
        generation: uuid::Uuid,
        request: uuid::Uuid,
        session: crate::panes::SessionId,
        admissions: Vec<crate::saved_sources::Admission>,
        directory: PathBuf,
    },
    ReadSavedSource {
        generation: uuid::Uuid,
        request: uuid::Uuid,
        node: uuid::Uuid,
        url: String,
        target: crate::saved_sources::Target,
        admission: crate::saved_sources::Admission,
        directory: PathBuf,
    },
    ResearchSnapshot {
        context: crate::research::Context,
        selected: Option<Vec<crate::saved_sources::Key>>,
        max_chars: Option<usize>,
        max_metadata_chars: Option<usize>,
        budget: Option<crate::research_storage::SharedReadBudget>,
        reply: std::sync::mpsc::SyncSender<
            Result<Vec<crate::saved_sources::Entry>, crate::research_storage::SourceReadError>,
        >,
    },
    ResearchSource {
        context: crate::research::Context,
        target: crate::saved_sources::Target,
        budget: Option<crate::research_storage::SharedReadBudget>,
        reply: std::sync::mpsc::SyncSender<
            Result<crate::saved_sources::Content, crate::research_storage::SourceReadError>,
        >,
    },
    InferenceSnapshot {
        owner: String,
        reply: std::sync::mpsc::SyncSender<
            Result<Vec<eidetic::models::recall::RetainedSourceText>, String>,
        >,
    },
    InferenceSource {
        source: eidetic::models::recall::RecallSourceId,
        version: String,
        reply: std::sync::mpsc::SyncSender<Result<String, String>>,
    },
    Record {
        owner: String,
        url: String,
        transition: TraceTransition,
        at_ms: u64,
    },
    RecordText {
        url: String,
        text: String,
    },
    CaptureSourceDocument {
        capture_generation: uuid::Uuid,
        request: crate::source_capture::CaptureRequest,
        directory: PathBuf,
        edition: Option<std::sync::Arc<fetch::peer::PeerAssets>>,
        document: Option<crate::content::FetchedDocument>,
    },
    AcknowledgeSourceCapture {
        capture_generation: uuid::Uuid,
        request: crate::source_capture::CaptureRequest,
        directory: PathBuf,
    },
    Flush,
    Recall {
        query: String,
        limit: usize,
        sources: Vec<RecallSource>,
        config: RecallConfig,
    },
    Reopen {
        directory: PathBuf,
        capture_generation: uuid::Uuid,
    },
    Release(std::sync::mpsc::SyncSender<()>),
}

#[cfg(test)]
#[path = "trail_memory/source_capture_tests.rs"]
mod source_capture_tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MintReceipt {
    pub traces: usize,
    pub events: usize,
    pub pages: usize,
    pub pages_with_text: usize,
    pub collapsed_urls: usize,
    pub corpus_bytes: usize,
    pub text_bytes: usize,
    pub lexical: Duration,
    pub frecency: Duration,
    pub page_table: Duration,
    pub candidates: Duration,
    pub candidate_bytes: usize,
    pub total: Duration,
}

struct RecallIndex {
    minted: MintedRecall,
    #[cfg(test)]
    receipt: MintReceipt,
}

struct RecallRequest<'a> {
    sources: &'a [RecallSource],
    query: &'a str,
    limit: usize,
    config: RecallConfig,
}

#[cfg(test)]
#[path = "trail_memory_evaluation.rs"]
mod evaluation;

#[cfg(test)]
#[path = "trail_memory/tests.rs"]
mod tests;

pub(crate) struct TrailInferenceOwner(pub std::sync::Arc<ActorHandle<TrailCommand>>);

#[cfg(test)]
#[path = "trail_memory/inference_owner_tests.rs"]
mod inference_owner_tests;

#[path = "trail_memory/source_capture_receipts.rs"]
mod source_capture_receipts;

pub(crate) struct CaptureInferenceOwner {
    pub trail: std::sync::Arc<ActorHandle<TrailCommand>>,
    pub bridge: crate::research::Bridge,
}

#[cfg(test)]
#[cfg(feature = "authoring")]
#[path = "trail_memory/research_owner_tests.rs"]
mod research_owner_tests;

#[cfg(test)]
#[cfg(feature = "authoring")]
#[path = "trail_memory/m5_inspection.rs"]
mod m5_inspection;

#[path = "trail_memory/memory_dir.rs"]
mod memory_dir;
#[path = "trail_memory/source_custody_snapshot.rs"]
mod source_custody_snapshot;
pub use memory_dir::memory_dir;
#[path = "trail_memory/sealed_memory_dir.rs"]
mod sealed_memory_dir;
use sealed_memory_dir::sealed_memory_dir;
#[path = "trail_memory/navigation.rs"]
mod navigation;
pub use navigation::navigation;
#[path = "trail_memory/now_ms.rs"]
mod now_ms;
use now_ms::now_ms;
#[path = "trail_memory/open_memory.rs"]
mod open_memory;
use open_memory::open_memory;
#[path = "trail_memory/flush.rs"]
mod flush;
use flush::flush;
#[path = "trail_memory/keep_page_text.rs"]
mod keep_page_text;
use keep_page_text::keep_page_text;
#[path = "trail_memory/capture_source_document.rs"]
#[cfg(test)]
mod capture_source_document;
#[cfg(test)]
use capture_source_document::capture_source_document;
#[path = "trail_memory/capture_core.rs"]
mod capture_core;
#[cfg(test)]
#[path = "trail_memory/capture_golden_tests.rs"]
mod capture_golden_tests;
#[cfg(test)]
pub(crate) use capture_core::verify_source_document;
pub(crate) use capture_core::{capture_source_document_in, verify_source_document_typed};
#[path = "trail_memory/stored_page_texts.rs"]
mod stored_page_texts;
use stored_page_texts::stored_page_texts;
#[path = "trail_memory/mint_receipt_emit.rs"]
mod mint_receipt_emit;
#[path = "trail_memory/recall.rs"]
mod recall;
#[path = "trail_memory/recall_index_mint.rs"]
mod recall_index_mint;
use recall::recall;
#[path = "trail_memory/spawn_trail.rs"]
mod spawn_trail;
pub use spawn_trail::spawn_trail;
#[path = "trail_memory/spawn_trail_with_capture_library.rs"]
mod spawn_trail_with_capture_library;
pub(crate) use spawn_trail_with_capture_library::spawn_trail_with_capture_library;
#[path = "trail_memory/spawn_trail_for_session.rs"]
mod spawn_trail_for_session;
pub(crate) use spawn_trail_for_session::spawn_trail_for_session;
pub(crate) use spawn_trail_for_session::spawn_trail_for_session_with_limits;
#[path = "trail_memory/impl_crate_inference_service_retained_source_owner.rs"]
mod impl_crate_inference_service_retained_source_owner;
#[path = "trail_memory/inference_owner.rs"]
mod inference_owner;
use inference_owner::inference_owner;
#[path = "trail_memory/inference_snapshot.rs"]
mod inference_snapshot;
use inference_snapshot::inference_snapshot;
#[path = "trail_memory/inference_source.rs"]
mod inference_source;
use inference_source::inference_source;
#[path = "trail_memory/emit_capture_recovery.rs"]
mod emit_capture_recovery;
#[path = "trail_memory/emit_sealed_capture_recovery.rs"]
mod emit_sealed_capture_recovery;
use emit_sealed_capture_recovery::emit_sealed_capture_recovery;
#[path = "trail_memory/impl_crate_inference_service_retained_source_owner_2.rs"]
mod impl_crate_inference_service_retained_source_owner_2;

#[path = "trail_memory/worker.rs"]
mod worker;

#[cfg(test)]
#[path = "trail_memory/storage_owner_review_tests.rs"]
mod storage_owner_review_tests;
