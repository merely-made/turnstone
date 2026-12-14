// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! An exact document read grant is narrower than the shared Place doors.
use eidetic::Hash;
use gemot::moot::constitution::ConstitutionRules;
use gemot::moot::{MootAccessLevel, MootMember, MootSnapshot};
use uuid::Uuid;

use crate::place::PlaceId;
use crate::place::version::KeptVersionScope;

/// Names both the immutable retained version and the exact capture it binds.
/// The principal is a Personae root, not a device or a transport identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MootVersionRead {
    pub(crate) moot: PlaceId,
    pub(crate) version: Uuid,
    pub(crate) capture: Hash,
    pub(crate) person: [u8; 32],
}

impl MootVersionRead {
    pub(super) fn in_scope(scope: KeptVersionScope, person: [u8; 32]) -> Self {
        Self {
            moot: scope.moot,
            version: scope.version,
            capture: scope.capture,
            person,
        }
    }

    pub(crate) fn capability_path(self) -> String {
        format!(
            "moot/{}/kept/{}/{}-{}/read",
            String::from(self.moot),
            self.version,
            self.capture.func().name(),
            self.capture.to_hex()
        )
    }

    /// Authorize against a current signed fold, never a cached Place projection.
    pub(super) fn authorize_snapshot(
        self,
        snapshot: &MootSnapshot,
        now_ms: u64,
    ) -> Result<[u8; 32], String> {
        if snapshot.moot_id.0 != self.moot.0 {
            return Err("Moot authority does not match the version request".into());
        }
        self.read_grant(
            &snapshot.governance.rules,
            &snapshot.membership.members,
            now_ms,
        )
        .ok_or_else(|| "The Moot has not granted this person access to that version".into())
    }

    fn read_grant(
        self,
        rules: &ConstitutionRules,
        members: &[MootMember],
        now_ms: u64,
    ) -> Option<[u8; 32]> {
        if !members
            .iter()
            .any(|member| member.member == self.person && member.access >= MootAccessLevel::Read)
        {
            return None;
        }
        let path = self.capability_path();
        // Generic `grant_covers` also accepts an ancestor of this path.
        // An invitation, general access, or a sibling version cannot cover it.
        rules.capability_grants.values().find_map(|grant| {
            (grant.path_prefix == path && grant.covers(self.person, &path, now_ms))
                .then_some(grant.id)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemot::moot::constitution::CapabilityGrant;

    #[test]
    fn version_grant_is_exact_in_moot_person_version_digest_and_time() {
        let scope = MootVersionRead {
            moot: PlaceId([1; 32]),
            version: Uuid::from_u128(2),
            capture: Hash::of(b"verified retained capture"),
            person: [3; 32],
        };
        let mut rules = ConstitutionRules::founder_only([4; 32]);
        let mut members = [MootMember {
            member: scope.person,
            access: MootAccessLevel::Read,
        }];
        let mut grant = CapabilityGrant {
            id: [5; 32],
            subject: scope.person,
            path_prefix: format!("moot/{}/kept", String::from(scope.moot)),
            not_before_ms: 10,
            expires_at_ms: Some(20),
            delegation_depth: 0,
        };
        rules.grant(grant.clone());
        assert!(rules.grant_covers(scope.person, &scope.capability_path(), 15));
        assert!(scope.read_grant(&rules, &members, 15).is_none());

        grant.path_prefix = scope.capability_path();
        rules.grant(grant.clone());
        assert_eq!(scope.read_grant(&rules, &members, 15), Some(grant.id));
        assert!(scope.read_grant(&rules, &members, 9).is_none());
        assert!(scope.read_grant(&rules, &members, 21).is_none());
        for other in [
            MootVersionRead {
                moot: PlaceId([6; 32]),
                ..scope
            },
            MootVersionRead {
                person: [7; 32],
                ..scope
            },
            MootVersionRead {
                version: Uuid::from_u128(8),
                ..scope
            },
            MootVersionRead {
                capture: Hash::of(b"another capture"),
                ..scope
            },
            MootVersionRead {
                capture: Hash::parse(&format!("sha2-256:{}", scope.capture.to_hex())).unwrap(),
                ..scope
            },
        ] {
            assert!(other.read_grant(&rules, &members, 15).is_none());
        }

        members[0].access = MootAccessLevel::Pull;
        assert!(scope.read_grant(&rules, &members, 15).is_none());
        members[0].access = MootAccessLevel::Write;
        assert_eq!(scope.read_grant(&rules, &members, 15), Some(grant.id));
        rules.revoke_grant(&grant.id);
        assert!(scope.read_grant(&rules, &members, 15).is_none());
    }
}
