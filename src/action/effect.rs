use super::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    LinkedQuery(Box<crate::linked_queries::Request>),
    LinkedQueryFile(
        crate::linked_queries::FileAction,
        crate::linked_queries::Stamp,
    ),
    ResearchRecords(crate::research_records::Job),
    ResearchSearch(crate::research_search::Request),
    CancelResearchSearch,
    ResearchCompare(crate::research_compare::Request),
    SaveReadingPreferences,
    ReopenContributedPane(crate::panes::PaneId),
    FocusPaneWindow(crate::panes::PaneId),
    RestoreReadingAnchor {
        target: crate::reading_view::ReadTarget,
        anchor: tabard::ReadingAnchor,
    },
    ReadFind {
        target: crate::reading_view::ReadTarget,
        query: String,
        step: Option<inker::DocumentFindDirection>,
        close: bool,
    },
    SaveGraphFolds {
        graph: crate::panes::GraphId,
    },
    SaveGraphSnapshot {
        graph: crate::panes::GraphId,
        runtime: uuid::Uuid,
        session: crate::panes::SessionId,
    },
    OpenThemeWorkshop,
    OpenAlembicWorkshop,
    FetchPage {
        request: fetch::FetchRequestId,
        supersedes: Option<fetch::FetchRequestId>,
        node: uuid::Uuid,
        url: String,
        owner_url: String,
        identity: Option<fetch::GeminiClientIdentity>,
        visit: fetch::Visit,
        asker: fetch::Asker,
    },
    CancelPage {
        request: fetch::FetchRequestId,
        node: uuid::Uuid,
    },
    FetchFeed {
        node: uuid::Uuid,
        url: String,
        identity: Option<fetch::GeminiClientIdentity>,
    },
    SubmitSmolweb {
        request: u64,
        source: Option<uuid::Uuid>,
        target: String,
        protocol: crate::ui::SmolwebSubmissionProtocol,
        body: Vec<u8>,
        mime: String,
        token: Option<SensitiveString>,
        identity: Option<fetch::GeminiClientIdentity>,
    },
    ReplaceGeminiTrust {
        node: uuid::Uuid,
        fetch_url: String,
        owner_url: String,
        target: String,
        pinned: String,
        seen: String,
    },
    FetchFavicon {
        node: uuid::Uuid,
        owner_url: String,
        url: String,
    },
    StoreImage {
        hex: String,
        bytes: Vec<u8>,
    },
    StoreDownload {
        node: uuid::Uuid,
        url: String,
        content_type: Option<String>,
        content_disposition: Option<String>,
        received_at_ms: u64,
        bytes: Vec<u8>,
    },
    SaveSession,
    PersistSettingsPaneRecord {
        pane: crate::panes::PaneId,
        request_id: uuid::Uuid,
    },
    SettingsPaneRecordResult {
        pane: crate::panes::PaneId,
        request_id: uuid::Uuid,
        result: Result<(), String>,
    },
    SaveArrangement(Box<crate::panes::named::ArrangementWrite>),
    SavePaneMinimum(crate::panes::minimums::Change),
    SaveChromeLayout(crate::chrome_layout::ChromeLayout),
    CopyText(String),
    ChooseKnotDocumentFile {
        read_only: bool,
    },
    CreateResearchNote {
        generation: uuid::Uuid,
    },
    #[cfg(feature = "authoring")]
    ClipToNotebook(Box<crate::app::notebook::Request>),
    #[cfg(feature = "authoring")]
    ClipDestination { prompt: uuid::Uuid, index: usize },
    ChooseResearchNote {
        choice: crate::app::research_note_arms::NoteChoice,
    },
    ChooseClipPackageFile,
    RetainProducerSelection {
        choice: crate::app::research_note_arms::NoteChoice,
        selection: crate::producer_retention::ProducerSelection,
    },
    ImportClipPackage(std::path::PathBuf),
    ShareSignedClip,
    ShareSignedFolder,
    People(PeopleCommand),
    ChooseClipExportFile {
        clip: eidetic::ManifestId,
    },
    ExportClipPackage {
        clip: eidetic::ManifestId,
        path: std::path::PathBuf,
        replace: bool,
    },
    ControlRetainedClip(crate::retained_clip::ClipRequest),
    OpenPlace {
        session: crate::panes::SessionId,
        generation: u64,
        binding: crate::place::PlaceBindingV1,
    },
    FoundPlace {
        session: crate::panes::SessionId,
        generation: u64,
        name: String,
    },
    OfferPlacePrekey {
        session: crate::panes::SessionId,
        generation: u64,
        moot: [u8; 32],
    },
    InvitePlace {
        session: crate::panes::SessionId,
        generation: u64,
        prekey: Vec<u8>,
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    },
    WritePlaceArtifact {
        path: String,
        bytes: Vec<u8>,
    },
    ReadPlaceArtifact {
        path: String,
        kind: PlaceArtifactKind,
    },
    JoinPlace {
        session: crate::panes::SessionId,
        generation: u64,
        invite: Box<crate::place::invite::PlaceInviteV1>,
    },
    SubmitMicron {
        request: u64,
        source: Option<uuid::Uuid>,
        submission: MicronSubmission,
    },
    CancelMicronSubmission {
        request: u64,
    },
    LeavePlace {
        session: crate::panes::SessionId,
        generation: u64,
        retained: crate::place::PlaceLeftSummary,
    },
    ReconnectPlace {
        session: crate::panes::SessionId,
        generation: u64,
        binding: crate::place::PlaceBindingV1,
        contact: Option<Box<crate::place::PlaceCardV1>>,
    },
    ClearPlaceLeftMark {
        session: crate::panes::SessionId,
    },
    RunPlaceCommand {
        session: crate::panes::SessionId,
        generation: u64,
        request: u64,
        command: crate::place::worker::PlaceCommand,
    },
    ResyncPlace {
        session: crate::panes::SessionId,
        generation: u64,
    },
    SetPlaceCollection {
        session: crate::panes::SessionId,
        generation: u64,
        selection: Option<crate::place::PlaceCollectionVersion>,
    },
    ClosePlace {
        session: crate::panes::SessionId,
        generation: u64,
    },
    SpawnContent {
        node: uuid::Uuid,
        url: String,
    },
    UpdateContent {
        node: uuid::Uuid,
        url: String,
    },
    CloseContent {
        node: uuid::Uuid,
    },
    ControlContent {
        node: uuid::Uuid,
        control: ContentControl,
    },
    ScaleContent {
        node: uuid::Uuid,
        scale: f32,
    },
    PageMedia {
        member: uuid::Uuid,
        command: PageMediaCommand,
    },
    CaptureContent {
        node: uuid::Uuid,
    },
    CaptureSourceDocument {
        capture_generation: uuid::Uuid,
        request: crate::source_capture::CaptureRequest,
    },
    PersistSourceCapture {
        request: uuid::Uuid,
    },
    CheckKeptSignature {
        pane: crate::panes::PaneId,
        target: crate::kept_signature::Target,
        choice: crate::kept_signature::Choice,
    },
    ValidateKeptSource {
        pane: crate::panes::PaneId,
        source: crate::saved_sources::KeptSource,
        shapes: crate::swatch_pane::validation::Shapes,
    },
    InspectKeptIdentity(crate::identity_inspection::SourceRequest),
    RevealValidationEvidence {
        pane: crate::panes::PaneId,
        target: crate::swatch_pane::validation::EvidenceTarget,
    },
    LoadSavedSources {
        generation: uuid::Uuid,
        request: uuid::Uuid,
        session: crate::panes::SessionId,
        admissions: Vec<crate::saved_sources::Admission>,
    },
    ReadSavedSource {
        generation: uuid::Uuid,
        request: uuid::Uuid,
        node: uuid::Uuid,
        url: String,
        target: crate::saved_sources::Target,
        admission: crate::saved_sources::Admission,
    },
    FindContent {
        node: uuid::Uuid,
        request: u64,
        query: String,
        direction: DocumentFindDirection,
        find_next: bool,
    },
    ClearContentFind {
        node: uuid::Uuid,
    },
    AnswerPermissionRequest {
        request: crate::user_agent_decision::UserAgentRequestKey,
        answer: inker::PermissionAnswer,
        retention: crate::web_policy::PermissionRetention,
    },
    AnswerAuthenticationRequest {
        request: crate::user_agent_decision::UserAgentRequestKey,
        credentials: Option<(SensitiveString, SensitiveString)>,
        remember_for_process: bool,
    },
    OpenWindow {
        ordinal: usize,
    },
    SwitchSession {
        id: crate::panes::SessionId,
    },
    ChooseSessionVersion {
        session: crate::panes::SessionId,
        side: browsing::Side,
    },
    RecordDeleted {
        record: RemovedRecord,
    },
    EmptyRecycleBin,
    ClearSiteData,
    FilterLists(crate::filter_lists::Command),
    Network(crate::network::Command),
    EditProfile(crate::app::sites::ProfileEdit),
    RecallQuery {
        query: String,
    },
    RecordPageText {
        url: String,
        text: String,
    },
    TrashSession {
        closing: crate::panes::SessionId,
        next: crate::panes::SessionId,
    },
    ModProjectPage(crate::action::ModProjectAction),
    RefreshHistoryPage {
        generation: u64,
        user_initiated: bool,
    },
    MarkForeignReadingDone {
        session: crate::panes::SessionId,
        member: uuid::Uuid,
        generation: u64,
    },
    SetHistoryPageSessions(pandect::HistorySessions),
    Redraw,
}
