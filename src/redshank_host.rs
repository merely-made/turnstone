use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use fetch::Fetch;

use redshank_model::{
    Annotation, AnnotationId, CaptureAnchor, ItemId, LibraryItem, MediaSource, NoteBody, Progress,
    RedshankModel, RepresentationIdentity, RepresentationReceipt,
};
use redshank_playback::{PlaybackCommand, PlaybackRuntime, PlaybackSnapshot, PlaybackState};
use redshank_storage::{JsonDirectoryStore, ModelStore};
use redshank_surfaces::{
    CompactCommand, CompactPlayerState, Face, NoteKind, NoteMarker, NoteOpenWarning, NowPlaying,
    SourceKind, TransportState,
};

pub const MODEL_DIR: &str = "redshank";

#[derive(Clone)]
struct PendingNoteOpen {
    token: u64,
    id: AnnotationId,
    approximate: bool,
    aligned: bool,
    span: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Output {
    Device,
    #[default]
    Silent,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct HostOutcome {
    pub model_changed: bool,
    pub added_note: Option<AnnotationId>,
    pub notice: Option<String>,
}

pub struct RedshankHost {
    model: RedshankModel,
    store: Option<JsonDirectoryStore>,
    #[cfg(feature = "audio")]
    pub(crate) graph: crate::audio::OutputGraph,
    #[cfg(feature = "audio")]
    mount: std::cell::OnceCell<redshank_playback::PlaybackMount>,
    runtime: OnceLock<PlaybackRuntime>,
    playback_wake: Option<armillary::Wake>,
    retained_voice: Arc<std::sync::Mutex<Option<(String, Vec<u8>)>>>,
    fetch: Option<Arc<dyn Fetch>>,
    output: Output,
    token: u64,
    control_generation: uuid::Uuid,
    selected: Option<ItemId>,
    resumed_from_ms: Option<u64>,
    anchors: BTreeMap<ItemId, CaptureAnchor>,
    capture_generations: BTreeMap<ItemId, uuid::Uuid>,
    next_note: u64,
    pending_note_open: Option<PendingNoteOpen>,
    pending_note_seek: Option<u64>,
    next_note_seek: u64,
    hold_progress: bool,
    span_stop_ms: Option<u64>,
    note_warning: Option<NoteOpenWarning>,
}

#[cfg(test)]
#[path = "redshank_host/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "redshank_host/note_capture_tests.rs"]
mod note_capture_tests;

#[path = "redshank_host/feed_title.rs"]
mod feed_title;
#[path = "redshank_host/host_outcome_changed.rs"]
mod host_outcome_changed;
#[path = "redshank_host/impl_default_for_redshank_host.rs"]
mod impl_default_for_redshank_host;
#[path = "redshank_host/redshank_host_command.rs"]
mod redshank_host_command;
#[path = "redshank_host/redshank_host_project.rs"]
mod redshank_host_project;
#[path = "redshank_host/redshank_host_retained_voice_preview.rs"]
mod redshank_host_retained_voice_preview;
use feed_title::feed_title;
#[path = "redshank_host/face.rs"]
mod face;
use face::face;
#[path = "redshank_host/format_tag.rs"]
mod format_tag;
use format_tag::format_tag;

#[cfg(test)]
#[path = "redshank_host/startup_tests.rs"]
mod startup_tests;

#[path = "redshank_host/lazy_playback.rs"]
mod lazy_playback;
