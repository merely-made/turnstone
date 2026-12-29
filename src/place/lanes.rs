use std::sync::Arc;

use commons::chat::ChatExt;
use commons::encrypted::{COMMONS_ENCRYPTED_GRAPH_LANE, EncryptedCommonsExt};
use gemot::moot::MootLanes;
use graphshell_host::admission::open_session;
use graphshell_host::network_carrier::{
    CarrierRuntime, NetworkCarrier, dial_projection_session, projection_binding,
};
use identity::IdentityProvider;
use insigne::delegation::{DelegationCertificate, DelegationParent};
use notochord::{HandshakeLimits, NetworkId, TrafficClass};
use stickleback::GroupKeyExt;
use murm_sync::overlay::MdnsDiscoveryMode;
use murm_sync::{GroupKeySync, IrohOverlay, JoinedSpace, sync_overlay_topic};
use transport::{IrohStream, IrohTransport, PeerID, Transport};

use crate::place::PlaceBindingV1;
use crate::place::projection_host::{
    ProjectionServing, ProjectionSetup, ProjectionWatchCounters, projection_profile,
    projection_scope,
};
use crate::place::worker::{OpenPlace, PlaceSigner};

const WATCH_TICK: std::time::Duration = std::time::Duration::from_millis(250);

const LEAVE_BUDGET: std::time::Duration = std::time::Duration::from_secs(10);

pub(crate) struct LiveLanes {
    watcher: Option<tokio::task::JoinHandle<()>>,
    pub(crate) catalogue: Arc<murm_sync::advertisements::Advertisements>,
    pub(crate) catalogue_clock: Arc<std::sync::atomic::AtomicBool>,
    local_rendezvous: Vec<String>,
    dialed_rendezvous: usize,
    joined: Option<JoinedLanes>,
    moot: [u8; 32],
    projection: Option<ProjectionServing>,
    directory: SessionDirectory,
    _transport: Arc<IrohOverlay>,
    _runtime: Option<tokio::runtime::Runtime>,
}

struct JoinedLanes {
    moot: MootLanes,
    graph: JoinedSpace<EncryptedCommonsExt>,
    chat: JoinedSpace<ChatExt>,
    group_keys: JoinedSpace<GroupKeyExt>,
}

struct LaneCounters {
    catalogue: Arc<murm_sync::advertisements::Advertisements>,
    catalogue_clock: Arc<std::sync::atomic::AtomicBool>,
    handles: Vec<std::sync::Arc<std::sync::Mutex<murm_sync::SyncStatus>>>,
    projection: Option<ProjectionWatchCounters>,
}

#[cfg(test)]
#[path = "lanes/tests.rs"]
mod tests;

#[path = "lanes/visit_proof.rs"]
mod visit_proof;
pub(crate) use visit_proof::{PlaceProjectionCarrier, SessionDirectory, VisitProof};

pub(crate) struct HolderDial {
    transport: Arc<IrohOverlay>,
    handle: tokio::runtime::Handle,
    hello: notochord::SessionHello,
    proof: VisitProof,
    holder: Option<[u8; 32]>,
    ticket: String,
}

#[path = "lanes/dial_holder.rs"]
mod dial_holder;
#[path = "lanes/impl_drop_for_live_lanes.rs"]
mod impl_drop_for_live_lanes;
#[path = "lanes/joined_lanes_leave_and_wait.rs"]
mod joined_lanes_leave_and_wait;
#[path = "lanes/lane_counters_total.rs"]
mod lane_counters_total;
#[path = "lanes/live_lanes_leave_and_wait.rs"]
mod live_lanes_leave_and_wait;
pub(crate) use dial_holder::dial_holder;
#[path = "lanes/holder_dial.rs"]
mod holder_dial;
#[path = "lanes/holder_dial_open.rs"]
mod holder_dial_open;
pub(crate) use holder_dial::holder_dial;
#[path = "lanes/group_key_overlay.rs"]
mod group_key_overlay;
use group_key_overlay::group_key_overlay;
#[path = "lanes/place_identity.rs"]
mod place_identity;
pub(crate) use place_identity::{
    PlaceIdentity, SeatSigner, RETICULUM_NOISE_LABEL, present, reticulum_label, transport_label,
};
#[path = "lanes/join_live.rs"]
mod join_live;
pub(crate) use join_live::join_live;
#[cfg(test)]
pub(crate) use join_live::join_live_on_lan;

#[path = "lanes/catalogue.rs"]
mod catalogue;

use catalogue::catalogue_topic;
