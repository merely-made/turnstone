use serde::{Deserialize, Serialize};

use crate::place::{PlaceBindingError, PlaceBindingV1};

pub const PLACE_INVITE_VERSION: u16 = 1;

pub const P2PANDA_ENDPOINT_TICKET: &str = "p2panda.endpoint-ticket.v1";

const MAX_INLINE_ARTIFACT_BYTES: usize = 1024 * 1024;
const MAX_MEDIA_TYPE_LEN: usize = 128;
const MAX_ADDRESS_LEN: usize = 2048;
pub(crate) const MAX_RENDEZVOUS: usize = 16;
const MAX_MEMBERSHIP_HEADS: usize = 256;
const MAX_CARRIER_LEN: usize = 128;
const MAX_HINT_LEN: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtifactRefV1 {
    Inline {
        media_type: String,
        digest: [u8; 32],
        bytes: Vec<u8>,
    },
    Addressed {
        media_type: String,
        digest: [u8; 32],
        address: String,
    },
}

impl ArtifactRefV1 {
    pub fn media_type(&self) -> &str {
        match self {
            Self::Inline { media_type, .. } | Self::Addressed { media_type, .. } => media_type,
        }
    }

    pub fn digest(&self) -> &[u8; 32] {
        match self {
            Self::Inline { digest, .. } | Self::Addressed { digest, .. } => digest,
        }
    }

    pub fn verified_bytes(&self, field: &'static str) -> Result<&[u8], InviteError> {
        match self {
            Self::Inline {
                digest,
                bytes,
                media_type,
            } => {
                if media_type.len() > MAX_MEDIA_TYPE_LEN {
                    return Err(InviteError::FieldTooLong {
                        field,
                        length: media_type.len(),
                        maximum: MAX_MEDIA_TYPE_LEN,
                    });
                }
                if bytes.len() > MAX_INLINE_ARTIFACT_BYTES {
                    return Err(InviteError::ArtifactTooLarge {
                        field,
                        length: bytes.len(),
                        maximum: MAX_INLINE_ARTIFACT_BYTES,
                    });
                }
                let actual = proofs::Digest::blake3(bytes);
                if actual.bytes.as_slice() != digest.as_slice() {
                    return Err(InviteError::ArtifactDigestMismatch { field });
                }
                Ok(bytes)
            },
            Self::Addressed {
                media_type,
                address,
                ..
            } => {
                if media_type.len() > MAX_MEDIA_TYPE_LEN {
                    return Err(InviteError::FieldTooLong {
                        field,
                        length: media_type.len(),
                        maximum: MAX_MEDIA_TYPE_LEN,
                    });
                }
                if address.len() > MAX_ADDRESS_LEN {
                    return Err(InviteError::FieldTooLong {
                        field,
                        length: address.len(),
                        maximum: MAX_ADDRESS_LEN,
                    });
                }
                Err(InviteError::UnfetchedArtifact { field })
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RendezvousV1 {
    pub carrier: String,
    pub hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceInviteV1 {
    pub version: u16,
    pub binding: PlaceBindingV1,
    pub founder: [u8; 32],
    pub inviter: [u8; 32],
    pub inviter_prekey: ArtifactRefV1,
    pub governance: ArtifactRefV1,
    pub key_welcome: ArtifactRefV1,
    pub key_direct: ArtifactRefV1,
    pub expected_epoch: [u8; 32],
    pub membership_heads: Vec<[u8; 32]>,
    pub not_after_ms: u64,
    pub rendezvous: Vec<RendezvousV1>,
    #[serde(default)]
    pub projection_grant: Option<ArtifactRefV1>,
    /// A second machine of the member receives the original permission
    /// in its own private inbox. This is not a newly issued grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_welcome: Option<ArtifactRefV1>,
}

impl PlaceInviteV1 {
    pub fn validate(&self) -> Result<(), InviteError> {
        if self.version != PLACE_INVITE_VERSION {
            return Err(InviteError::UnsupportedVersion(self.version));
        }
        self.binding.validate().map_err(InviteError::Binding)?;
        if self.membership_heads.is_empty() {
            return Err(InviteError::NoMembershipHeads);
        }
        if self.membership_heads.len() > MAX_MEMBERSHIP_HEADS {
            return Err(InviteError::FieldTooLong {
                field: "membership heads",
                length: self.membership_heads.len(),
                maximum: MAX_MEMBERSHIP_HEADS,
            });
        }
        if self.rendezvous.len() > MAX_RENDEZVOUS {
            return Err(InviteError::TooManyRendezvous {
                count: self.rendezvous.len(),
                maximum: MAX_RENDEZVOUS,
            });
        }
        for entry in &self.rendezvous {
            if entry.carrier.trim().is_empty() {
                return Err(InviteError::EmptyCarrier);
            }
            if entry.carrier.len() > MAX_CARRIER_LEN {
                return Err(InviteError::FieldTooLong {
                    field: "rendezvous carrier",
                    length: entry.carrier.len(),
                    maximum: MAX_CARRIER_LEN,
                });
            }
            if entry.hint.len() > MAX_HINT_LEN {
                return Err(InviteError::FieldTooLong {
                    field: "rendezvous hint",
                    length: entry.hint.len(),
                    maximum: MAX_HINT_LEN,
                });
            }
        }
        for (artifact, field) in [
            (&self.governance, "governance artifact"),
            (&self.key_welcome, "key welcome artifact"),
            (&self.key_direct, "recipient welcome artifact"),
            (&self.inviter_prekey, "inviter pre-key artifact"),
        ]
        .into_iter()
        .chain(
            self.projection_grant
                .as_ref()
                .map(|artifact| (artifact, "projection grant artifact")),
        )
        .chain(self.private_welcome.as_ref().map(|artifact| (artifact, "private welcome"))) {
            match artifact.verified_bytes(field) {
                Ok(_) | Err(InviteError::UnfetchedArtifact { .. }) => {},
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    pub fn dialable(&self) -> impl Iterator<Item = &RendezvousV1> {
        self.rendezvous
            .iter()
            .filter(|entry| entry.carrier == P2PANDA_ENDPOINT_TICKET)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InviteError {
    UnsupportedVersion(u16),
    Binding(PlaceBindingError),
    TooManyRendezvous {
        count: usize,
        maximum: usize,
    },
    EmptyCarrier,
    NoMembershipHeads,
    FieldTooLong {
        field: &'static str,
        length: usize,
        maximum: usize,
    },
    ArtifactTooLarge {
        field: &'static str,
        length: usize,
        maximum: usize,
    },
    ArtifactDigestMismatch {
        field: &'static str,
    },
    UnfetchedArtifact {
        field: &'static str,
    },
}

impl std::fmt::Display for InviteError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedVersion(version) => {
                write!(formatter, "unsupported place invite version {version}")
            },
            Self::Binding(error) => write!(formatter, "invitation binding: {error}"),
            Self::TooManyRendezvous { count, maximum } => write!(
                formatter,
                "invitation carries {count} rendezvous entries; maximum is {maximum}"
            ),
            Self::EmptyCarrier => write!(formatter, "rendezvous carrier tag is empty"),
            Self::NoMembershipHeads => write!(
                formatter,
                "invitation pins no membership heads for its group epoch"
            ),
            Self::FieldTooLong {
                field,
                length,
                maximum,
            } => write!(formatter, "{field} is {length} bytes; maximum is {maximum}"),
            Self::ArtifactTooLarge {
                field,
                length,
                maximum,
            } => write!(formatter, "{field} is {length} bytes; maximum is {maximum}"),
            Self::ArtifactDigestMismatch { field } => {
                write!(formatter, "{field} does not match its declared digest")
            },
            Self::UnfetchedArtifact { field } => {
                write!(formatter, "{field} is addressed and has not been fetched")
            },
        }
    }
}

impl std::error::Error for InviteError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::{ChatSpaceId, PlaceId, SharedContainerId};

    fn inline(bytes: &[u8]) -> ArtifactRefV1 {
        let digest = proofs::Digest::blake3(bytes);
        ArtifactRefV1::Inline {
            media_type: "application/vnd.mere.gemot-drop".into(),
            digest: digest.bytes.as_slice().try_into().unwrap(),
            bytes: bytes.to_vec(),
        }
    }

    fn invite() -> PlaceInviteV1 {
        PlaceInviteV1 {
            version: PLACE_INVITE_VERSION,
            binding: PlaceBindingV1::new(
                PlaceId([1; 32]),
                SharedContainerId([2; 32]),
                ChatSpaceId([3; 32]),
                "hall",
            )
            .unwrap(),
            founder: [8; 32],
            inviter: [9; 32],
            inviter_prekey: inline(b"inviter pre-key bundle"),
            governance: inline(b"gemot native drop"),
            key_welcome: inline(b"group control frame"),
            key_direct: inline(b"recipient-bound direct frame"),
            expected_epoch: [4; 32],
            membership_heads: vec![[5; 32]],
            not_after_ms: 1_000,
            projection_grant: None,
            private_welcome: None,
            rendezvous: vec![RendezvousV1 {
                carrier: P2PANDA_ENDPOINT_TICKET.into(),
                hint: "ticket".into(),
            }],
        }
    }

    #[test]
    fn a_well_formed_invitation_round_trips_and_validates() {
        let invite = invite();
        invite.validate().unwrap();
        let json = serde_json::to_string(&invite).unwrap();
        let restored: PlaceInviteV1 = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, invite);
        assert_eq!(restored.dialable().count(), 1);
    }

    #[test]
    fn a_projection_grant_is_optional_and_digest_checked_like_the_rest() {
        let reader = invite();
        assert!(reader.projection_grant.is_none());
        reader.validate().unwrap();

        let mut writer = invite();
        writer.projection_grant = Some(inline(b"a signed projection grant"));
        writer.validate().unwrap();
        let json = serde_json::to_string(&writer).unwrap();
        let restored: PlaceInviteV1 = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, writer);
        assert!(restored.projection_grant.is_some());

        let mut fields: serde_json::Value = serde_json::from_str(&json).unwrap();
        fields.as_object_mut().unwrap().remove("projection_grant");
        let older: PlaceInviteV1 = serde_json::from_value(fields).unwrap();
        assert_eq!(older, reader_shaped(&writer));
        older.validate().unwrap();

        let mut tampered = writer.clone();
        let Some(ArtifactRefV1::Inline { bytes, .. }) = &mut tampered.projection_grant else {
            unreachable!("fixture is inline")
        };
        bytes.push(0);
        assert_eq!(
            tampered.validate(),
            Err(InviteError::ArtifactDigestMismatch {
                field: "projection grant artifact"
            })
        );
    }

    fn reader_shaped(invite: &PlaceInviteV1) -> PlaceInviteV1 {
        let mut without = invite.clone();
        without.projection_grant = None;
        without
    }

    #[test]
    fn a_tampered_artifact_is_refused_by_its_own_digest() {
        let mut invite = invite();
        let ArtifactRefV1::Inline { bytes, .. } = &mut invite.governance else {
            unreachable!("fixture is inline")
        };
        bytes.push(0);
        assert_eq!(
            invite.validate(),
            Err(InviteError::ArtifactDigestMismatch {
                field: "governance artifact"
            })
        );
    }

    #[test]
    fn an_oversized_inline_artifact_is_refused_before_it_is_trusted() {
        let mut invite = invite();
        invite.key_welcome = inline(&vec![0u8; MAX_INLINE_ARTIFACT_BYTES + 1]);
        assert_eq!(
            invite.validate(),
            Err(InviteError::ArtifactTooLarge {
                field: "key welcome artifact",
                length: MAX_INLINE_ARTIFACT_BYTES + 1,
                maximum: MAX_INLINE_ARTIFACT_BYTES,
            })
        );
    }

    #[test]
    fn an_unknown_carrier_survives_parsing_but_is_never_dialed() {
        let mut invite = invite();
        invite.rendezvous.insert(
            0,
            RendezvousV1 {
                carrier: "retinue.some-future-carrier.v9".into(),
                hint: "unknown".into(),
            },
        );
        invite.validate().unwrap();
        let dialable: Vec<_> = invite.dialable().collect();
        assert_eq!(dialable.len(), 1);
        assert_eq!(dialable[0].carrier, P2PANDA_ENDPOINT_TICKET);
    }

    #[test]
    fn an_addressed_artifact_never_reads_as_verified_empty() {
        let mut invite = invite();
        invite.governance = ArtifactRefV1::Addressed {
            media_type: "application/vnd.mere.gemot-drop".into(),
            digest: [7; 32],
            address: "https://example.invalid/drop".into(),
        };
        invite.validate().unwrap();
        assert_eq!(
            invite.governance.verified_bytes("governance artifact"),
            Err(InviteError::UnfetchedArtifact {
                field: "governance artifact"
            })
        );
    }

    #[test]
    fn version_and_binding_faults_are_named_distinctly() {
        let mut candidate = invite();
        candidate.version = 2;
        assert_eq!(
            candidate.validate(),
            Err(InviteError::UnsupportedVersion(2))
        );

        let mut candidate = invite();
        candidate.binding.default_channel = String::new();
        assert_eq!(
            candidate.validate(),
            Err(InviteError::Binding(PlaceBindingError::EmptyDefaultChannel))
        );
    }

    #[test]
    fn rendezvous_bounds_refuse_a_flooded_envelope() {
        let mut candidate = invite();
        candidate.rendezvous = (0..MAX_RENDEZVOUS + 1)
            .map(|index| RendezvousV1 {
                carrier: format!("carrier-{index}"),
                hint: String::new(),
            })
            .collect();
        assert_eq!(
            candidate.validate(),
            Err(InviteError::TooManyRendezvous {
                count: MAX_RENDEZVOUS + 1,
                maximum: MAX_RENDEZVOUS,
            })
        );

        let mut candidate = invite();
        candidate.rendezvous = vec![RendezvousV1 {
            carrier: "  ".into(),
            hint: String::new(),
        }];
        assert_eq!(candidate.validate(), Err(InviteError::EmptyCarrier));
    }
}
