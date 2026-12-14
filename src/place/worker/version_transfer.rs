// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A publisher's addressed exchange for the version's independent key scope.
use std::path::Path;

use eidetic::{Hash, pack::to_canonical};
use identity::IdentityProvider;
use pandect::document::{Capture, disclose::open_group_copy};
use stickleback::GroupSessionId;

use super::OpenPlace;
use super::version_authority::MootVersionRead;
use super::version_store::{Reader, StoredVersion, copy_digest, err};
use super::version_wire::{
    self, AuthorityCut, Delivery, Offer, ReaderPrekey, Receipt, SignedArtifact,
};
use crate::place::version::KeptVersionScope;

pub(super) struct Transfer<'a> {
    pub open: &'a OpenPlace,
    pub identity: &'a dyn IdentityProvider,
    pub now_ms: u64,
}

impl Transfer<'_> {
    pub fn local(&self) -> [u8; 32] {
        self.identity.master_public_key().to_bytes()
    }

    pub fn snapshot(&self, scope: KeptVersionScope) -> Result<gemot::moot::MootSnapshot, String> {
        if scope.moot != self.open.binding.moot || self.open.subject != self.local() {
            return Err("The version action does not belong to this open Place".into());
        }
        pollster::block_on(self.open.moot.snapshot()).map_err(err)
    }

    pub fn current(
        &self,
        scope: KeptVersionScope,
        people: impl IntoIterator<Item = [u8; 32]>,
    ) -> Result<AuthorityCut, String> {
        let snapshot = self.snapshot(scope)?;
        for person in people {
            MootVersionRead::in_scope(scope, person).authorize_snapshot(&snapshot, self.now_ms)?;
        }
        AuthorityCut::current(&snapshot)
    }

    pub fn offer(
        &self,
        scope: KeptVersionScope,
        person: [u8; 32],
        destination: &Path,
    ) -> Result<(), String> {
        let authority = self.current(scope, [self.local(), person])?;
        StoredVersion::seat(&self.open.directory, self.identity, scope, self.local())?;
        if self.current(scope, [self.local(), person])? != authority {
            return Err("Moot authority changed while preparing the offer".into());
        }
        let artifact = SignedArtifact::sign(
            Offer {
                scope,
                person,
                authority,
            },
            self.identity,
        )?;
        version_wire::write(destination, &artifact)
    }

    pub fn review_offered_withdrawal(
        &self,
        path: &Path,
        person: [u8; 32],
    ) -> Result<(KeptVersionScope, proofs::Digest), String> {
        let (publisher, offer) = version_wire::read::<Offer>(path)?;
        if publisher != self.local() || offer.person != person {
            return Err("Use your own signed offer for this exact reader".into());
        }
        let snapshot = self.snapshot(offer.scope)?;
        MootVersionRead::in_scope(offer.scope, publisher)
            .authorize_snapshot(&snapshot, self.now_ms)?;
        let state = StoredVersion::load(&self.open.directory, self.identity, offer.scope)?
            .ok_or("The publisher no longer holds this version's group state")?;
        if state.publisher != publisher {
            return Err("The offer does not name this publisher's version group".into());
        }
        // The file locates authority; it does not establish current authority.
        // Accept an old signed offer here even after its recipient was revoked.
        Ok((offer.scope, snapshot.governance.revision))
    }

    pub fn prepare_reader(&self, offer: &Path, destination: &Path) -> Result<(), String> {
        let (publisher, offer) = version_wire::read::<Offer>(offer)?;
        if offer.person != self.local()
            || self.current(offer.scope, [publisher, offer.person])? != offer.authority
        {
            return Err("The offer does not match this reader's current authority".into());
        }
        let state =
            StoredVersion::seat(&self.open.directory, self.identity, offer.scope, publisher)?;
        let prekey = ReaderPrekey {
            scope: offer.scope,
            publisher,
            prekey: state.prekey,
        };
        version_wire::write(destination, &SignedArtifact::sign(prekey, self.identity)?)
    }

    pub fn share(
        &self,
        scope: KeptVersionScope,
        person: [u8; 32],
        archive: &[u8],
        prekey: &Path,
        destination: &Path,
    ) -> Result<(), String> {
        let (actor, request) = version_wire::read::<ReaderPrekey>(prekey)?;
        if actor != person
            || request.publisher != self.local()
            || request.scope != scope
            || request.prekey.personae_root().map_err(err)? != person
        {
            return Err(
                "The reader prekey does not match the reviewed Place, person and version".into(),
            );
        }
        self.current(scope, [self.local(), person])?;
        open_group_copy(archive, scope.capture)?;
        let mut state =
            StoredVersion::seat(&self.open.directory, self.identity, scope, self.local())?;
        let current = self.current(
            scope,
            state
                .readers
                .values()
                .map(|reader| reader.person)
                .chain([self.local(), person]),
        )?;
        let mut session = state.session()?;
        if session.current_epoch().is_none() {
            state.frames.push(session.create(&[]).map_err(err)?);
        }
        session.register_prekey(&request.prekey).map_err(err)?;
        let recipient = request.prekey.recipient;
        if let std::collections::btree_map::Entry::Vacant(reader) = state.readers.entry(recipient) {
            let first_frame = state.frames.len();
            state.frames.push(session.add(recipient).map_err(err)?);
            reader.insert(Reader {
                person,
                first_frame,
            });
        }
        if state.ciphertext.is_none() {
            state.ciphertext = Some(session.seal_random(archive).map_err(err)?);
        }
        state.session = session.to_bytes().map_err(err)?;
        state.authority = Some(current.clone());
        let artifact = SignedArtifact::sign(state.delivery(recipient)?, self.identity)?;
        if self.current(
            scope,
            state
                .readers
                .values()
                .map(|reader| reader.person)
                .chain([self.local()]),
        )? != current
        {
            return Err("Moot authority changed while preparing the version copy".into());
        }
        state.save(&self.open.directory, self.identity)?;
        version_wire::write(destination, &artifact)
    }

    pub fn receive(
        &self,
        delivery: &Path,
        receipt: Option<&Path>,
    ) -> Result<(KeptVersionScope, Hash, Capture), String> {
        let (publisher, delivery) = version_wire::read::<Delivery>(delivery)?;
        let scope = delivery.scope;
        if self.local() != delivery.person
            || delivery.publisher.personae_root().map_err(err)? != publisher
        {
            return Err("The version delivery is addressed to someone else".into());
        }
        if self.current(scope, [publisher, self.local()])? != delivery.authority {
            return Err("The signed delivery no longer matches current Moot authority".into());
        }
        let mut state = StoredVersion::load(&self.open.directory, self.identity, scope)?
            .ok_or("Prepare the version reader's prekey before opening a delivery")?;
        if state.publisher != publisher || state.prekey.recipient != delivery.recipient {
            return Err("The delivery is addressed to another version seat".into());
        }
        let mut session = state.session()?;
        session.register_prekey(&delivery.publisher).map_err(err)?;
        for frame in &delivery.frames {
            let fingerprint = eidetic::Hash::of(&to_canonical(frame).map_err(err)?);
            match state.received.entry(frame.control.id) {
                std::collections::btree_map::Entry::Occupied(previous)
                    if *previous.get() != fingerprint =>
                {
                    return Err("A version control frame changed on retry".into());
                },
                std::collections::btree_map::Entry::Occupied(_) => continue,
                std::collections::btree_map::Entry::Vacant(previous) => {
                    session
                        .process(publisher, &frame.control, frame.direct.as_ref())
                        .map_err(err)?;
                    previous.insert(fingerprint);
                },
            }
        }
        if session.group() != GroupSessionId(scope.group_id())
            || !session.members().map_err(err)?.contains(&session.member())
            || session.current_epoch() != Some(delivery.ciphertext.epoch)
        {
            return Err("The delivery does not cover the current version epoch".into());
        }
        let archive = session.open(&delivery.ciphertext).map_err(err)?;
        let capture = open_group_copy(&archive, scope.capture)?;
        if let Some(old) = state.ciphertext.take()
            && old.epoch != delivery.ciphertext.epoch
        {
            state.retired.push(old);
        }
        state.session = session.to_bytes().map_err(err)?;
        let digest = copy_digest(&delivery.ciphertext)?;
        state.ciphertext = Some(delivery.ciphertext);
        state.authority = Some(delivery.authority.clone());
        state.retire_verified()?;
        if self.current(scope, [publisher, self.local()])? != delivery.authority {
            return Err("Moot authority changed during version verification".into());
        }
        state.save(&self.open.directory, self.identity)?;
        if let Some(path) = receipt {
            let proof = Receipt {
                scope,
                recipient: delivery.recipient,
                copy_digest: digest,
            };
            version_wire::write(path, &SignedArtifact::sign(proof, self.identity)?)?;
        }
        Ok((scope, digest, capture))
    }

    pub fn validate_open(&self, scope: KeptVersionScope, digest: Hash) -> Result<(), String> {
        let state = StoredVersion::load(&self.open.directory, self.identity, scope)?
            .ok_or("The verified version copy is no longer held")?;
        let current = self.current(scope, [state.publisher, self.local()])?;
        if state.authority.as_ref() != Some(&current) {
            return Err("Moot authority changed. Open a current version delivery.".into());
        }
        let ciphertext = state
            .ciphertext
            .as_ref()
            .ok_or("The verified version copy is no longer held")?;
        if copy_digest(ciphertext)? != digest
            || state.session()?.current_epoch() != Some(ciphertext.epoch)
        {
            return Err("The opened version copy has been superseded".into());
        }
        Ok(())
    }

    pub fn acknowledge(&self, path: &Path) -> Result<(), String> {
        let (person, receipt) = version_wire::read::<Receipt>(path)?;
        let mut state = StoredVersion::load(&self.open.directory, self.identity, receipt.scope)?
            .ok_or("There is no retained copy for this receipt")?;
        if self.local() != state.publisher
            || state
                .readers
                .get(&receipt.recipient)
                .map(|reader| reader.person)
                != Some(person)
        {
            return Err("The receipt signer does not own this version seat".into());
        }
        self.current(
            receipt.scope,
            state
                .readers
                .values()
                .map(|reader| reader.person)
                .chain([self.local()]),
        )?;
        let current = state
            .ciphertext
            .as_ref()
            .ok_or("There is no current version copy")?;
        if copy_digest(current)? != receipt.copy_digest {
            return Err("The receipt does not verify the current replacement copy".into());
        }
        if let Some(reader) = state.readers.get_mut(&receipt.recipient) {
            reader.first_frame = state.frames.len();
        }
        state.awaiting.remove(&receipt.recipient);
        state.retire_verified()?;
        state.save(&self.open.directory, self.identity)
    }
}
