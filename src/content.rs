use std::collections::HashMap;

use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineAvailability {
    Registered,
    Disabled,
    OnDemand { detail: String },
    Unavailable { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineFamily {
    Document,
    Surface,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineDescriptor {
    pub id: String,
    pub label: String,
    pub family: EngineFamily,
    pub availability: EngineAvailability,
}

pub const READER_LINEAGE_FACET: &str = "web.reader-lineage";

#[derive(Clone, Debug, PartialEq)]
pub enum NodeContent {
    Requested,
    Live,
    AwaitingInput,
    AwaitingCustody,
    AwaitingIdentity,
    AwaitingTrust,
    Failed(String),
    Refused(Refusal),
    Unreached(Unreached),
    NoView,
}

impl NodeContent {
    pub fn did_not_open(&self) -> bool {
        matches!(
            self,
            Self::Failed(_) | Self::Refused(_) | Self::Unreached(_)
        )
    }

    pub fn can_open_again(&self) -> bool {
        matches!(self, Self::Live | Self::Requested) || self.did_not_open()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusal {
    pub address: String,
    pub rule: String,
    pub list: Option<String>,
    pub link_followed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreached {
    pub address: String,
    pub why: fetch::WireError,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContentFacts {
    pub engine: String,
    pub lane: ContentLane,
    pub structure: Option<StructureFacts>,
    pub lineage: Option<ExtractionLineageFacts>,
    pub capabilities: DocumentCapabilityFacts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentLane {
    Document,
    Surface,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityStatus {
    Supported,
    Unsupported { reason: String },
    Partial { detail: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentCapabilityFacts {
    pub find_in_page: CapabilityStatus,
    pub page_zoom: CapabilityStatus,
    pub page_capture: CapabilityStatus,
    pub navigation: CapabilityStatus,
    pub request_filter: CapabilityStatus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageZoomFacts {
    pub requested: f32,
    pub applied: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractionLineageFacts {
    pub tool: String,
    pub version: String,
    pub selector: String,
    pub score: Option<i32>,
    pub block_count: usize,
}

pub type FetchedDocument = page_load::LoadedDocument;

pub type PageFetchPhase = page_load::LoadPhase;

#[derive(Clone, Debug, PartialEq)]
pub struct StructureFacts {
    pub title: Option<String>,
    pub headings: usize,
    pub links: usize,
    pub outline: Vec<OutlineFact>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineFact {
    pub depth: usize,
    pub role: &'static str,
    pub name: String,
}

#[derive(Debug)]
pub(crate) struct SurfaceTraversal {
    pub distance: usize,
    pub from: String,
    pub target: String,
    pub back: bool,
    pub request: Option<inker::webcue::RequestKey>,
}

#[derive(Debug)]
struct AdmittedResponse {
    token: Uuid,
    status: Option<u16>,
    identity: crate::source_capture::SourceIdentity,
    reading: std::sync::OnceLock<turnstone_ontology::Reading>,
}

#[derive(Debug, Default)]
pub struct ContentStates {
    pub(crate) live_views: HashMap<Uuid, live_views::LiveView>,
    pub(crate) source_copies: HashMap<Uuid, crate::reading_view::source::SourceCopy>,
    pub(crate) hosted_downloads: std::collections::HashSet<Uuid>,
    states: HashMap<Uuid, NodeContent>,
    facts: HashMap<Uuid, ContentFacts>,
    cue_reports: HashMap<Uuid, inker::webcue::CapabilityReport>,
    surface_traversals: HashMap<Uuid, SurfaceTraversal>,
    page_zoom: HashMap<Uuid, PageZoomFacts>,
    loads: HashMap<Uuid, page_load::PageLoad>,
    pub(crate) peer_assets: HashMap<Uuid, std::sync::Arc<fetch::peer::PeerAssets>>,
    source_admissions: HashMap<Uuid, AdmittedResponse>,
}

pub(crate) mod live_views;

#[cfg(test)]
#[path = "content/tests.rs"]
mod tests;

#[path = "content/engine_availability_is_selectable.rs"]
mod engine_availability_is_selectable;
#[path = "content/engine_label.rs"]
mod engine_label;
pub use engine_label::engine_label;
#[path = "content/capability_status_is_available.rs"]
mod capability_status_is_available;
#[path = "content/connection_report.rs"]
mod connection_report;
pub(crate) use connection_report::PAGE_ORIGIN;
#[path = "content/content_states_get.rs"]
mod content_states_get;
#[path = "content/impl_default_for_document_capability_facts.rs"]
mod impl_default_for_document_capability_facts;
