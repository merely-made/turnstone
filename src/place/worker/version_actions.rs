// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::io::ErrorKind;
use std::path::Path;

use gemot::moot::constitution::CapabilityGrant;
use pandect::document::disclose::open_group_copy;
use proofs::Digest;

use super::rekey_without::rotate_without;
use super::version_authority::MootVersionRead;
use super::version_store::{StoredVersion, err};
use super::version_transfer::Transfer;
use super::version_wire::{self, AuthorityCut, SignedArtifact};
use crate::place::version::{KeptVersionAction, KeptVersionResult, KeptVersionScope};

impl Transfer<'_> {
    pub(super) fn execute(&self, action: KeptVersionAction) -> Result<KeptVersionResult, String> {
        let status = match action {
            KeptVersionAction::ReviewAuthority { moot } => {
                if self.open.binding.moot != moot || self.open.subject != self.local() {
                    return Err("This version command belongs to a different Place".into());
                }
                let current = pollster::block_on(self.open.moot.snapshot()).map_err(err)?;
                return Ok(KeptVersionResult::Authority(current.governance.revision));
            },
            KeptVersionAction::ReviewOfferedWithdrawal { offer, person } => {
                let (scope, expected) = self.review_offered_withdrawal(&offer, person)?;
                return Ok(KeptVersionResult::WithdrawalReview {
                    scope,
                    person,
                    expected,
                });
            },
            KeptVersionAction::Grant {
                scope,
                person,
                expected,
                lifetime_ms,
            } => {
                self.grant(scope, person, &expected, lifetime_ms)?;
                "Moot version grant accepted".into()
            },
            KeptVersionAction::Offer {
                scope,
                person,
                destination,
            } => {
                self.offer(scope, person, &destination)?;
                "Version offer saved".into()
            },
            KeptVersionAction::PrepareReader { offer, destination } => {
                self.prepare_reader(&offer, &destination)?;
                "Prekey saved for this version".into()
            },
            KeptVersionAction::Share {
                scope,
                person,
                archive,
                prekey,
                destination,
            } => {
                self.share(scope, person, &archive, &prekey, &destination)?;
                "Protected version saved for the selected reader".into()
            },
            KeptVersionAction::Open {
                delivery,
                verified_receipt,
            } => {
                let (scope, copy_digest, capture) =
                    self.receive(&delivery, verified_receipt.as_deref())?;
                return Ok(KeptVersionResult::Opened {
                    scope,
                    copy_digest,
                    capture: Box::new(capture),
                });
            },
            KeptVersionAction::ValidateOpen { scope, copy_digest } => {
                self.validate_open(scope, copy_digest)?;
                return Ok(KeptVersionResult::Current);
            },
            KeptVersionAction::Acknowledge { receipt } => {
                self.acknowledge(&receipt)?;
                "Replacement receipt verified".into()
            },
            KeptVersionAction::Revoke {
                scope,
                person,
                expected,
                destination,
            } => {
                let waiting = self.revoke(scope, person, &expected, &destination)?;
                if waiting == 0 {
                    "Version access withdrawn. No surviving receipts are pending.".into()
                } else {
                    format!(
                        "Version access withdrawn. Old keys are held for {waiting} surviving readers."
                    )
                }
            },
        };
        Ok(KeptVersionResult::Written(status))
    }

    fn grant(
        &self,
        scope: KeptVersionScope,
        person: [u8; 32],
        expected: &Digest,
        lifetime_ms: Option<u64>,
    ) -> Result<(), String> {
        let snapshot = self.snapshot(scope)?;
        if !snapshot.membership.members.iter().any(|member| {
            member.member == person && member.access >= gemot::moot::MootAccessLevel::Read
        }) {
            return Err(
                "The proposed version grant does not name an eligible current reader".into(),
            );
        }
        let expires_at_ms = lifetime_ms
            .map(|duration| {
                self.now_ms
                    .checked_add(duration)
                    .ok_or("Grant lifetime is too long")
            })
            .transpose()?;
        let path = MootVersionRead::in_scope(scope, person).capability_path();
        let mut id = blake3::Hasher::new();
        id.update(b"turnstone.kept-version.read-grant/v1\0");
        id.update(&person);
        id.update(path.as_bytes());
        let grant = CapabilityGrant {
            id: *id.finalize().as_bytes(),
            subject: person,
            path_prefix: path,
            not_before_ms: self.now_ms,
            expires_at_ms,
            delegation_depth: 0,
        };
        let signer = super::founding_key(self.identity, scope.moot.0)?;
        let operation = pollster::block_on(self.open.moot.issue_grant_with_receipt(
            &signer,
            expected,
            grant,
            self.now_ms,
        ))
        .map_err(err)?;
        self.publish_version_authority(operation)?;
        let accepted = self.snapshot(scope)?;
        MootVersionRead::in_scope(scope, person)
            .authorize_snapshot(&accepted, self.now_ms)
            .map_err(|error| {
                format!("Grant proposal recorded; access is not effective yet: {error}")
            })?;
        Ok(())
    }

    fn revoke(
        &self,
        scope: KeptVersionScope,
        person: [u8; 32],
        expected: &Digest,
        destination: &Path,
    ) -> Result<usize, String> {
        match std::fs::symlink_metadata(destination) {
            Err(error) if error.kind() == ErrorKind::NotFound => (),
            Ok(_) => return Err("Choose a new directory for the replacement deliveries".into()),
            Err(error) => return Err(err(error)),
        }
        if person == self.local() {
            return Err("A publisher cannot remove its own version seat".into());
        }
        let mut state = StoredVersion::load(&self.open.directory, self.identity, scope)?
            .ok_or("There is no retained publisher copy for that version")?;
        if state.publisher != self.local() {
            return Err("This profile does not control the version's key scope".into());
        }
        let mut snapshot = self.snapshot(scope)?;
        if &snapshot.governance.revision != expected {
            return Err("Moot authority changed; review the withdrawal again".into());
        }
        MootVersionRead::in_scope(scope, self.local())
            .authorize_snapshot(&snapshot, self.now_ms)?;
        let path = MootVersionRead::in_scope(scope, person).capability_path();
        let mut notification = Ok(());
        if snapshot
            .governance
            .rules
            .capability_grants
            .values()
            .any(|grant| grant.subject == person && grant.path_prefix == path)
        {
            let signer = super::founding_key(self.identity, scope.moot.0)?;
            let operation = pollster::block_on(self.open.moot.withdraw_grants_with_receipt(
                &signer,
                expected,
                person,
                &path,
                self.now_ms,
            ))
            .map_err(err)?;
            notification = self.publish_version_authority(operation);
            snapshot = self.snapshot(scope)?;
        }
        if snapshot
            .governance
            .rules
            .capability_grants
            .values()
            .any(|grant| grant.subject == person && grant.path_prefix == path)
        {
            notification?;
            return Err("Withdrawal recorded. The Moot has not yet accepted it.".into());
        }

        let current = AuthorityCut::current(&snapshot)?;
        let removed = state
            .readers
            .iter()
            .filter_map(|(seat, reader)| {
                MootVersionRead::in_scope(scope, reader.person)
                    .authorize_snapshot(&snapshot, self.now_ms)
                    .is_err()
                    .then_some(*seat)
            })
            .collect::<Vec<_>>();
        if !removed.is_empty() {
            let mut session = state.session()?;
            let old = state
                .ciphertext
                .take()
                .ok_or("The previous version copy is absent")?;
            let archive = session.open(&old).map_err(err)?;
            open_group_copy(&archive, scope.capture)?;
            state
                .frames
                .extend(rotate_without(&mut session, removed.iter().copied())?);
            let replacement = session.seal_random(&archive).map_err(err)?;
            let reopened = session.open(&replacement).map_err(err)?;
            open_group_copy(&reopened, scope.capture)?;
            state.retired.push(old);
            state.ciphertext = Some(replacement);
            for seat in removed {
                state.readers.remove(&seat);
            }
            state.awaiting = state.readers.keys().copied().collect();
            state.session = session.to_bytes().map_err(err)?;
        }
        state.authority = Some(current.clone());
        state.retire_verified()?;

        let survivors = state
            .readers
            .values()
            .map(|reader| reader.person)
            .chain([self.local()]);
        if self.current(scope, survivors)? != current {
            return Err("Moot authority changed while rotating the version".into());
        }
        // Persist before emitting any update. A failed file write can be
        // retried without rotating a second time or losing the old copy.
        state.save(&self.open.directory, self.identity)?;
        if !state.awaiting.is_empty() {
            std::fs::create_dir(destination).map_err(err)?;
            for &seat in &state.awaiting {
                let packet = SignedArtifact::sign(state.delivery(seat)?, self.identity)?;
                let name = format!(
                    "{}.version-delivery",
                    blake3::Hash::from_bytes(seat.0).to_hex()
                );
                version_wire::write(&destination.join(name), &packet)?;
            }
        }
        notification?;
        Ok(state.awaiting.len())
    }

    fn publish_version_authority(
        &self,
        operation: stickleback::Operation<gemot::moot::constitution::ConstitutionExt>,
    ) -> Result<(), String> {
        if let Some(lanes) = &self.open.lanes {
            lanes.publish_constitution(operation)?;
        }
        Ok(())
    }
}
