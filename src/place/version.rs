use std::path::PathBuf;

use eidetic::Hash;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::PlaceId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptVersionScope {
    pub(crate) moot: PlaceId,
    pub(crate) version: Uuid,
    pub(crate) capture: Hash,
}

impl KeptVersionScope {
    pub(crate) fn group_id(self) -> [u8; 32] {
        let mut digest = blake3::Hasher::new();
        digest.update(b"turnstone.kept-version.group/v1\0");
        digest.update(&self.moot.0);
        digest.update(self.version.as_bytes());
        digest.update(&self.capture.to_multihash_bytes());
        *digest.finalize().as_bytes()
    }
}

pub(crate) fn review_destination(moot: PlaceId, person: [u8; 32]) -> String {
    format!(
        "moot/{}/person/{}",
        String::from(moot),
        blake3::Hash::from_bytes(person).to_hex()
    )
}

pub enum KeptVersionAction {
    ReviewAuthority {
        moot: PlaceId,
    },
    ReviewOfferedWithdrawal {
        offer: PathBuf,
        person: [u8; 32],
    },
    Grant {
        scope: KeptVersionScope,
        person: [u8; 32],
        expected: proofs::Digest,
        lifetime_ms: Option<u64>,
    },
    Offer {
        scope: KeptVersionScope,
        person: [u8; 32],
        destination: PathBuf,
    },
    PrepareReader {
        offer: PathBuf,
        destination: PathBuf,
    },
    Share {
        scope: KeptVersionScope,
        person: [u8; 32],
        archive: Vec<u8>,
        prekey: PathBuf,
        destination: PathBuf,
    },
    Open {
        delivery: PathBuf,
        verified_receipt: Option<PathBuf>,
    },
    ValidateOpen {
        scope: KeptVersionScope,
        copy_digest: Hash,
    },
    Acknowledge {
        receipt: PathBuf,
    },
    Revoke {
        scope: KeptVersionScope,
        person: [u8; 32],
        expected: proofs::Digest,
        destination: PathBuf,
    },
}

pub enum KeptVersionResult {
    Authority(proofs::Digest),
    WithdrawalReview {
        scope: KeptVersionScope,
        person: [u8; 32],
        expected: proofs::Digest,
    },
    Written(String),
    Opened {
        scope: KeptVersionScope,
        copy_digest: Hash,
        capture: Box<pandect::document::Capture>,
    },
    Current,
}
