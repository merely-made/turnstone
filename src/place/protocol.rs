use super::{PlaceBindingV1, PlaceCollectionVersion, invite::PlaceInviteV1};
use crate::{identity::RootIdentity, panes::SessionId};
use std::{path::PathBuf, sync::Arc};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthorityClock {
    SystemTime,
    Fixed(u64),
}

#[derive(Clone, Debug)]
pub struct PlaceWorkerSettings {
    #[cfg(feature = "peers")]
    pub retention: gemot::moot::MootRetentionSettings,
    #[cfg(feature = "peers")]
    pub founding_admission: mien::Policy,
    pub authority_clock: AuthorityClock,
    pub(crate) capture_library: crate::place::captured_collection::LocalCaptureLibrary,
    pub knot_root: Option<PathBuf>,
    pub knot_max_source_bytes: u64,
}

pub enum PlaceWorkerCommand {
    Open {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        binding: PlaceBindingV1,
    },
    Join {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        invite: Box<PlaceInviteV1>,
    },
    Reconnect {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        binding: PlaceBindingV1,
        contact: Option<Box<crate::place::PlaceCardV1>>,
    },
    Found {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        name: String,
    },
    OfferPrekey {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        moot: [u8; 32],
    },
    Invite {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        prekey: Vec<u8>,
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    },
    Resync {
        session: SessionId,
        generation: u64,
    },
    #[cfg(feature = "place-reticulum")]
    CatchUpGraph {
        session: SessionId,
        generation: u64,
        route: super::worker::ReticulumGraphRoute,
        peer: super::worker::ReticulumGraphContact,
        reply: std::sync::mpsc::Sender<Result<(), String>>,
    },
    SetCollection {
        session: SessionId,
        generation: u64,
        selection: Option<PlaceCollectionVersion>,
    },
    Author {
        session: SessionId,
        generation: u64,
        request: u64,
        command: PlaceCommand,
    },
    #[cfg(feature = "peers")]
    KeptVersion {
        session: SessionId,
        generation: u64,
        moot: super::PlaceId,
        action: super::version::KeptVersionAction,
        reply: std::sync::mpsc::Sender<Result<super::version::KeptVersionResult, String>>,
        wake: Arc<dyn Fn() + Send + Sync>,
    },
    VisitDocument {
        session: SessionId,
        generation: u64,
        directory: PathBuf,
        holder_root: [u8; 32],
        path: String,
        request: u64,
    },
    Release(std::sync::mpsc::SyncSender<()>),
    AdoptIdentity(Arc<RootIdentity>),
    RetireIdentity(std::sync::mpsc::SyncSender<()>),
    #[cfg(test)]
    Abandon(std::sync::mpsc::SyncSender<()>),
    #[cfg(test)]
    Freeze(std::time::Duration, std::sync::mpsc::SyncSender<()>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceCommand {
    AdvertiseSite(super::catalogue::CatalogueSiteDraft),
    WithdrawSite { collection: [u8;32] },
    ReviewListings { digest: [u8; 32] },
    KeepListing(super::catalogue::ListingChoice),
    OpenCatalogue { digest: [u8;32] },
    SendMessage {
        channel: String,
        body: String,
    },
    ShareNode {
        address: String,
    },
    RevokeMember {
        member: [u8; 32],
    },
}

#[cfg(feature = "peers")]
use gemot::moot::MootRetentionSettings;
#[cfg(feature = "peers")]
use gemot::moot::{AvailabilityPolicy, ErasurePolicy, KeepBound, PolicyRevision};
#[cfg(feature = "peers")]
use proofs::Digest;
const DEFAULT_KNOT_MAX_SOURCE_BYTES: u64 = 8 * 1024 * 1024;
#[path = "worker/authority_clock_now_ms.rs"]
mod clock;
#[path = "worker/impl_default_for_place_worker_settings.rs"]
mod defaults;
