use serde::{Deserialize, Serialize};

pub(crate) mod captured_collection;
pub mod catalogue;
pub(crate) mod contract;
pub mod invite;
#[cfg(feature = "peers")]
pub(crate) mod lanes;
#[cfg(not(feature = "peers"))]
#[path = "disabled/place_lanes.rs"]
pub(crate) mod lanes;
pub mod projection;
#[cfg(feature = "peers")]
pub(crate) mod projection_host;
pub(crate) mod protocol;
pub(crate) mod rendezvous;
#[cfg(feature = "peers")]
pub mod version;
#[cfg(feature = "peers")]
pub mod worker;
#[cfg(not(feature = "peers"))]
#[path = "disabled/place_worker.rs"]
pub mod worker;

macro_rules! place_id {
    ($name:ident, $kind:literal) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub [u8; 32]);

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                encode_hex(&value.0)
            }
        }

        impl TryFrom<String> for $name {
            type Error = PlaceIdError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                decode_hex($kind, &value).map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::Serializer,
            {
                serializer.serialize_str(&encode_hex(&self.0))
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: serde::Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::try_from(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

place_id!(PlaceId, "Moot id");
place_id!(SharedContainerId, "Commons root container id");
place_id!(ChatSpaceId, "Commons chat space id");
place_id!(PlaceCollectionId, "Moot collection id");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceMember {
    pub root: [u8; 32],
    pub access: PlaceMemberAccess,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceMemberAccess {
    Pull,
    Read,
    Write,
    Manage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaceStanding {
    #[default]
    Member,
    MembershipRevoked,
    GrantRevoked,
    GrantExpired { at_ms: u64 },
}

const ELIDE_HEAD: usize = 12;
const ELIDE_TAIL: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfflinePlaceSnapshot {
    pub personae_root: [u8; 32],
    pub founder: [u8; 32],
    pub name: String,
    pub graph_digest: String,
    pub chat_digest: String,
    pub sync: Option<PlaceSyncSnapshot>,
    pub reticulum_graph_active: bool,
    pub permissions: Option<PlacePermissionSnapshot>,
    pub standing: PlaceStanding,
    pub members: Vec<PlaceMember>,
    pub moot: MootCache,
    pub graph: GraphCache,
    pub chat: ChatCache,
    pub group: GroupCache,
    pub captured: CapturedCollectionCache,
    pub captured_selection: CapturedCollectionSelection,
    pub collection_choices: Vec<PlaceCollectionChoice>,
    pub catalogues: Vec<catalogue::DiscoveredSite>,
    pub listing_review: Option<catalogue::ListingReview>,
    pub catalogue_error: Option<String>,
    pub catalogue_navigation: Option<String>,
    pub shared: projection::SharedGraph,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaceSyncSnapshot {
    pub lanes: Vec<PlaceLaneSnapshot>,
    pub projection: Option<PlaceProjectionSnapshot>,
    pub local_rendezvous: Vec<String>,
    pub dialed_rendezvous: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceProjectionSnapshot {
    pub live_sessions: u32,
    pub refused: u64,
    pub route: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacePermissionSnapshot {
    pub message_write: bool,
    pub graph_write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceLaneSnapshot {
    pub name: &'static str,
    pub syncing: bool,
    pub sync_rounds: u64,
    pub ops_received: u64,
    pub last_activity_ms: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CapturedCollectionSelection {
    #[default]
    AllEffective,
    Collection {
        requested: PlaceCollectionVersion,
        status: CapturedCollectionSelectionStatus,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapturedCollectionSelectionStatus {
    Ready {
        name: String,
        effective_contributions: usize,
        pending_facts: usize,
    },
    Stale { current: PlaceCollectionVersion },
    Unavailable,
    ForeignMoot,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CapturedCollectionCache {
    pub groups: Vec<CapturedContentGroup>,
    pub rejected: Vec<CapturedContributionStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedContentGroup {
    pub extraction_schema: String,
    pub normalization: String,
    pub reader_profile: String,
    pub canonical_text_hash: String,
    pub canonical_text_iri: String,
    pub canonical_text: String,
    pub contributions: Vec<CapturedContribution>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedContribution {
    pub share_operation: [u8; 32],
    pub annotation_manifest: [u8; 32],
    pub contributor: [u8; 32],
    pub source: String,
    pub title: String,
    pub shared_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedContributionStatus {
    pub share_operation: [u8; 32],
    pub annotation_manifest: [u8; 32],
    pub title: String,
    pub reason: CapturedRejectionReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapturedRejectionReason {
    UnsupportedSchema(String),
    MissingRecord,
    InvalidRecord(String),
    LibraryUnavailable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedSearchHit {
    pub canonical_text_hash: String,
    pub title: String,
    pub source: String,
    pub contribution_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MootCache {
    pub membership_epoch: u64,
    pub members: usize,
    pub roster_members: usize,
    pub delegated_certificates: usize,
    pub standing_operations: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphCache {
    pub nodes: usize,
    pub edges: usize,
    pub pending_causality: usize,
    pub pending_authority: usize,
    pub revoked_authority: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatCache {
    pub channels: usize,
    pub messages: usize,
    pub deleted_messages: usize,
    pub pending_causality: usize,
    pub pending_authority: usize,
    pub revoked_authority: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupCache {
    pub members: usize,
    pub epochs: usize,
    pub has_current_epoch: bool,
    pub pending_frames: usize,
    pub refused_frames: usize,
    pub parked_records: u64,
    pub readmitted_records: u64,
    pub evicted_records: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceState {
    Personal,
    Joining {
        generation: u64,
    },
    Opening {
        binding: PlaceBindingV1,
        generation: u64,
    },
    Offline {
        binding: PlaceBindingV1,
        generation: u64,
        snapshot: OfflinePlaceSnapshot,
    },
    Degraded {
        binding: PlaceBindingV1,
        generation: u64,
        error: String,
    },
    Failed {
        error: String,
    },
    Left {
        binding: PlaceBindingV1,
        retained: PlaceLeftSummary,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaceLeftSummary {
    pub graph_nodes: usize,
    pub chat_messages: usize,
    pub members: usize,
}

#[cfg(test)]
#[cfg(feature = "peers")]
#[path = "place/tests.rs"]
mod tests;

#[path = "place/encode_hex.rs"]
mod encode_hex;
use encode_hex::encode_hex;
#[path = "place/decode_hex.rs"]
mod decode_hex;
use decode_hex::decode_hex;
#[path = "place/hex32.rs"]
mod hex32;
#[path = "place/impl_std_error_error_for_place.rs"]
mod impl_std_error_error_for_place;
#[path = "place/impl_std_error_error_for_place_2.rs"]
mod impl_std_error_error_for_place_2;
#[path = "place/impl_std_fmt_display_for_place.rs"]
mod impl_std_fmt_display_for_place;
#[path = "place/impl_std_fmt_display_for_place_2.rs"]
mod impl_std_fmt_display_for_place_2;
#[path = "place/place_binding_v1_new.rs"]
mod place_binding_v1_new;
#[path = "place/place_card_v1_validate.rs"]
mod place_card_v1_validate;
#[path = "place/place_prekey_offer_v1_prekey_bytes.rs"]
mod place_prekey_offer_v1_prekey_bytes;
pub use hex32::hex32;
#[path = "place/utc_ms.rs"]
mod utc_ms;
pub use utc_ms::utc_ms;
#[path = "place/split_invite_lifetime.rs"]
mod split_invite_lifetime;
pub use split_invite_lifetime::split_invite_lifetime;
#[path = "place/elide_middle.rs"]
mod elide_middle;
#[path = "place/place_member_access_label.rs"]
mod place_member_access_label;
#[path = "place/place_standing_status_line.rs"]
mod place_standing_status_line;
pub use elide_middle::elide_middle;
#[path = "place/captured_collection_cache_search.rs"]
mod captured_collection_cache_search;
#[path = "place/impl_default_for_place_state.rs"]
mod impl_default_for_place_state;
#[path = "place/place_binding_version.rs"]
mod place_binding_version;
#[path = "place/place_lane_snapshot_label.rs"]
mod place_lane_snapshot_label;
#[path = "place/place_state_status_lines.rs"]
mod place_state_status_lines;
pub use place_binding_version::PLACE_BINDING_VERSION;
#[path = "place/place_id_error.rs"]
mod place_id_error;
pub use place_id_error::PlaceIdError;
#[path = "place/place_collection_version.rs"]
mod place_collection_version;
pub use place_collection_version::PlaceCollectionVersion;
#[path = "place/place_collection_choice.rs"]
mod place_collection_choice;
pub use place_collection_choice::PlaceCollectionChoice;
#[path = "place/place_binding_v1.rs"]
mod place_binding_v1;
pub use place_binding_v1::PlaceBindingV1;
#[path = "place/place_binding_error.rs"]
mod place_binding_error;
pub use place_binding_error::PlaceBindingError;
#[path = "place/place_card_version.rs"]
mod place_card_version;
pub use place_card_version::PLACE_CARD_VERSION;
#[path = "place/place_card_v1.rs"]
mod place_card_v1;
pub use place_card_v1::PlaceCardV1;
#[path = "place/place_prekey_offer_v1.rs"]
mod place_prekey_offer_v1;
pub use place_prekey_offer_v1::PlacePrekeyOfferV1;
#[path = "place/place_invite_access.rs"]
mod place_invite_access;
pub use place_invite_access::PlaceInviteAccess;
