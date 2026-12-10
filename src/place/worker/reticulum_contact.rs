// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A place graph's Reticulum contact (persona document D99, D101).

use graphshell_host::invitation::Contact;

use crate::place::SharedContainerId;

/// What a saved version 1 contact is answered with (persona document D99).
pub const EXCHANGE_AGAIN: &str =
    "this Reticulum contact predates device documents (version 1) and is refused; exchange contacts again";

const CONTACT_VERSION: u16 = 2;

/// Out-of-band routing hint and the device as its documents show it
/// (persona document D99, D101). The per-place carrier helps locate the
/// peer; the documents give its persona, which read admission checks
/// against the place's retained membership, and the carrier listed under
/// [`RETICULUM_NOISE_LABEL`](crate::place::lanes::RETICULUM_NOISE_LABEL),
/// which signs the Noise handshake.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "ContactRecord", into = "ContactRecord")]
pub struct ReticulumGraphContact {
    pub carrier: [u8; 32],
    noise: Contact,
}

/// A contact as exchanged. A version 1 record is read only to be refused.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ContactRecord {
    #[serde(default)]
    version: u16,
    carrier: [u8; 32],
    #[serde(default)]
    persona: String,
    #[serde(default)]
    device: String,
    #[serde(default, skip_serializing)]
    noise: Option<serde::de::IgnoredAny>,
}

impl TryFrom<ContactRecord> for ReticulumGraphContact {
    type Error = String;

    fn try_from(record: ContactRecord) -> Result<Self, String> {
        if record.version != CONTACT_VERSION {
            return Err(EXCHANGE_AGAIN.into());
        }
        let label = crate::place::lanes::RETICULUM_NOISE_LABEL;
        Ok(Self {
            carrier: record.carrier,
            noise: Contact::from_documents(label, record.persona, record.device)?,
        })
    }
}

impl From<ReticulumGraphContact> for ContactRecord {
    fn from(contact: ReticulumGraphContact) -> Self {
        let (persona, device) = contact.noise.documents();
        Self {
            version: CONTACT_VERSION,
            carrier: contact.carrier,
            persona: persona.to_owned(),
            device: device.to_owned(),
            noise: None,
        }
    }
}

impl ReticulumGraphContact {
    /// Build this profile's contact for exchange with an enrolled peer.
    pub fn for_graph(
        identity: &dyn crate::place::lanes::PlaceIdentity,
        container: SharedContainerId,
    ) -> Result<Self, String> {
        let carrier = identity.carrier(&crate::place::lanes::reticulum_label(container.0))?;
        let label = crate::place::lanes::RETICULUM_NOISE_LABEL;
        let (persona, device) = identity.documents(label)?;
        Ok(Self {
            carrier: carrier.public_key().to_bytes(),
            noise: Contact::from_documents(label, persona, device)?,
        })
    }

    /// The persona whose device this is.
    pub fn root(&self) -> [u8; 32] {
        self.noise.root()
    }

    /// The carrier the device lists under `reticulum`: its Noise key.
    pub(super) fn noise_peer(&self) -> [u8; 32] {
        self.noise.peer()
    }
}
