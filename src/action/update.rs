use super::*;

pub enum Update {
    KeptSignatureChecked(Box<crate::kept_signature::Reply>),
    KeptSourceValidated(Box<crate::swatch_pane::validation::Reply>),
    KeptIdentityInputsLoaded {
        request: crate::identity_inspection::SourceRequest,
        result: Result<crate::identity_inspection::Inputs, String>,
    },
    KeptIdentityInspectionFinished(crate::identity_inspection::Report),
    LinkedQuery(Box<crate::linked_queries::Response>),
    NeighborhoodReopened(Box<crate::swatch_pane::NeighborhoodReply>),
    ResearchRecords(crate::research_records::JobResult),
    SharedSource(Box<crate::trail_memory::shared_source::Reply>),
    ResearchCompareFinished {
        request: crate::research_compare::Request,
        result:
            Result<crate::research_compare::ResultView, crate::research_storage::SourceReadError>,
    },
    ResearchSearchFinished {
        request: crate::research_search::Request,
        result:
            Result<eidetic_search::query::SearchResult, crate::research_storage::SourceReadError>,
    },
    ReadingFindChanged {
        target: crate::reading_view::ReadTarget,
        query: String,
        result: Result<inker::DocumentFindState, String>,
    },
    SavedSourcesLoaded {
        generation: uuid::Uuid,
        request: uuid::Uuid,
        session: crate::panes::SessionId,
        admissions: Vec<crate::saved_sources::Admission>,
        result: Result<Vec<crate::saved_sources::Entry>, crate::research_storage::SourceReadError>,
    },
    SavedSourceRead {
        generation: uuid::Uuid,
        request: uuid::Uuid,
        node: uuid::Uuid,
        url: String,
        target: crate::saved_sources::Target,
        result: Result<crate::saved_sources::Content, crate::research_storage::SourceReadError>,
    },
    PageStreamed {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        response_url: String,
        content_type: Option<String>,
        bytes: Vec<u8>,
    },
    PageFetched {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        result: Result<FetchedPage, String>,
    },
    FeedFetched {
        node: uuid::Uuid,
        url: String,
        result: Result<FetchedPage, String>,
    },
    PageSourceFetched {
        node: uuid::Uuid,
        url: String,
        result: Result<FetchedPage, String>,
    },
    SmolwebSubmitted {
        request: u64,
        source: Option<uuid::Uuid>,
        target: String,
        result: Result<SmolwebSubmissionReceipt, String>,
    },
    SmolwebInputRequested {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        input_url: String,
        prompt: String,
        sensitive: bool,
    },
    GeminiIdentityRequested {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        identity_url: String,
        prompt: String,
    },
    GeminiCertificateChanged {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        fetch_url: String,
        target: String,
        pinned: String,
        seen: String,
    },
    PageStopped {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
    },
    PageRefused {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        refused: String,
    },
    PageUnreached {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
        url: String,
        page: crate::content::Unreached,
    },
    FaviconFetched {
        node: uuid::Uuid,
        owner_url: String,
        bytes: Vec<u8>,
    },
    DownloadStored {
        node: uuid::Uuid,
        url: String,
        content_type: Option<String>,
        content_disposition: Option<String>,
        received_at_ms: u64,
        byte_size: u64,
        result: Result<StoredDownload, String>,
    },
    ContentSpawned {
        node: uuid::Uuid,
        facts: Option<crate::content::ContentFacts>,
    },
    DocumentFindChanged {
        node: uuid::Uuid,
        request: u64,
        query: String,
        result: Result<DocumentFindModel, String>,
    },
    PermissionRequested {
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        origin: String,
        descriptors: Vec<inker::PermissionDescriptor>,
    },
    AuthenticationRequested {
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        host: String,
        port: u16,
        realm: Option<String>,
        scheme: String,
        is_proxy: Option<bool>,
    },
    PermissionRequestFinished {
        request: crate::user_agent_decision::UserAgentRequestKey,
        answer: inker::PermissionAnswer,
        retention: crate::web_policy::PermissionRetention,
        terminal: bool,
        result: Result<(), String>,
    },
    AuthenticationRequestFinished {
        request: crate::user_agent_decision::UserAgentRequestKey,
        supplied_credentials: bool,
        remember_for_process: bool,
        terminal: bool,
        result: Result<(), String>,
    },
    UserAgentRequestWithdrawn {
        request: crate::user_agent_decision::UserAgentRequestKey,
        kind: &'static str,
        reason: &'static str,
    },
    ContentSourceCaptured {
        node: uuid::Uuid,
        url: String,
        document: crate::content::FetchedDocument,
    },
    ContentFailed {
        node: uuid::Uuid,
        error: String,
    },
    ContentNoView {
        node: uuid::Uuid,
    },
    BinListed {
        records: Vec<RemovedRecord>,
    },
    BinReady {
        directory: std::path::PathBuf,
    },
    BinFailed {
        error: String,
    },
    RecallHits {
        query: String,
        hits: Vec<RecallHit>,
    },
    RecallFailed {
        error: String,
    },
    SourceDocumentCaptured {
        capture_generation: uuid::Uuid,
        request: crate::source_capture::CaptureRequest,
        result: Result<StoredSourceDocument, crate::research_storage::SourceReadError>,
    },
    SourceCaptureRecovered {
        capture_generation: uuid::Uuid,
        request: crate::source_capture::CaptureRequest,
        stored: Option<StoredSourceDocument>,
    },
    SourceCaptureSaved {
        capture_generation: uuid::Uuid,
        request: uuid::Uuid,
        result: Result<(), crate::research_storage::SourceReadError>,
    },
    SourceCaptureRecoveryFailed {
        capture_generation: uuid::Uuid,
        error: crate::research_storage::SourceReadError,
    },
    SourceCaptureRevalidated {
        capture_generation: uuid::Uuid,
        request: crate::source_capture::CaptureRequest,
        stored: StoredSourceDocument,
    },
    PlaceOpened {
        session: crate::panes::SessionId,
        generation: u64,
        result: Result<crate::place::OfflinePlaceSnapshot, String>,
    },
    #[allow(private_interfaces)]
    PlaceDocumentVisit {
        session: crate::panes::SessionId,
        generation: u64,
        request: u64,
        holder_root: [u8; 32],
        path: String,
        result: Result<Box<crate::place::lanes::HolderDial>, String>,
    },
    PlaceLanesAdvanced {
        session: crate::panes::SessionId,
        generation: u64,
    },
    PlaceCommandDone {
        session: crate::panes::SessionId,
        generation: u64,
        request: u64,
        result: Result<crate::place::OfflinePlaceSnapshot, String>,
    },
    PlaceCollectionSet {
        session: crate::panes::SessionId,
        generation: u64,
        result: Result<crate::place::OfflinePlaceSnapshot, String>,
    },
    PlaceFounded {
        session: crate::panes::SessionId,
        generation: u64,
        result: Result<
            (
                crate::place::PlaceBindingV1,
                crate::place::OfflinePlaceSnapshot,
            ),
            String,
        >,
    },
    PlacePrekeyOffered {
        session: crate::panes::SessionId,
        generation: u64,
        result: Result<Vec<u8>, String>,
    },
    PlaceInvited {
        session: crate::panes::SessionId,
        generation: u64,
        result: Result<Box<crate::place::invite::PlaceInviteV1>, String>,
    },
    PlaceJoined {
        session: crate::panes::SessionId,
        generation: u64,
        result: Result<
            (
                crate::place::PlaceBindingV1,
                crate::place::OfflinePlaceSnapshot,
            ),
            String,
        >,
    },
    HistoryPageReady {
        generation: u64,
        user_initiated: bool,
        model: Box<crate::history_page::HistoryPageModel>,
    },
}
