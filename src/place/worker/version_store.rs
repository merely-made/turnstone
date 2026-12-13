// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! One sealed record per version scope, including the recoverable outbox.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use eidetic::{Hash, pack::to_canonical};
use identity::{IdentityProvider, SealedRecordStorage};
use serde::{Deserialize, Serialize};
use stickleback::{
    DataKeyring, GroupCiphertext, GroupControlId, GroupPrekeyBundle, GroupRecipientId,
    GroupSession, GroupSessionDispatch, GroupSessionId,
};

use super::version_wire::{AuthorityCut, Control, Delivery};
use crate::place::version::KeptVersionScope;

const RECORD: &str = "kept-version";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Reader {
    pub person: [u8; 32],
    /// The first control needed by this reader. A welcome is self-contained.
    pub first_frame: usize,
}

#[derive(Serialize, Deserialize)]
pub(super) struct StoredVersion {
    pub scope: KeptVersionScope,
    pub publisher: [u8; 32],
    pub prekey: GroupPrekeyBundle,
    pub session: Vec<u8>,
    pub frames: Vec<GroupSessionDispatch>,
    #[serde(with = "pairs")]
    pub readers: BTreeMap<GroupRecipientId, Reader>,
    #[serde(with = "pairs")]
    pub received: BTreeMap<GroupControlId, Hash>,
    pub ciphertext: Option<GroupCiphertext>,
    pub authority: Option<AuthorityCut>,
    pub retired: Vec<GroupCiphertext>,
    /// The publisher still needs proof of a surviving copy from these seats.
    pub awaiting: BTreeSet<GroupRecipientId>,
}

impl StoredVersion {
    pub fn load(
        directory: &Path,
        identity: &dyn IdentityProvider,
        scope: KeptVersionScope,
    ) -> Result<Option<Self>, String> {
        let store = open_store(directory, identity, scope)?;
        let record: Option<Self> = store.load_record(RECORD).map_err(err)?;
        if let Some(state) = &record {
            if state.scope != scope
                || state.session()?.personae_root() != identity.master_public_key().to_bytes()
            {
                return Err(
                    "Sealed version state does not belong to this recipient and scope".into(),
                );
            }
        }
        Ok(record)
    }

    pub fn seat(
        directory: &Path,
        identity: &dyn IdentityProvider,
        scope: KeptVersionScope,
        publisher: [u8; 32],
    ) -> Result<Self, String> {
        if let Some(state) = Self::load(directory, identity, scope)? {
            if state.publisher != publisher {
                return Err("This version is already bound to a different publisher".into());
            }
            return Ok(state);
        }
        let (session, prekey) =
            GroupSession::new(GroupSessionId(scope.group_id()), identity).map_err(err)?;
        let state = Self {
            scope,
            publisher,
            prekey,
            session: session.to_bytes().map_err(err)?,
            frames: Vec::new(),
            readers: BTreeMap::new(),
            received: BTreeMap::new(),
            ciphertext: None,
            authority: None,
            retired: Vec::new(),
            awaiting: BTreeSet::new(),
        };
        state.save(directory, identity)?;
        Ok(state)
    }

    pub fn session(&self) -> Result<GroupSession, String> {
        let session = GroupSession::from_bytes(&self.session).map_err(err)?;
        if session.group() != GroupSessionId(self.scope.group_id())
            || self.prekey.group != session.group()
            || self.prekey.recipient != session.member()
        {
            return Err("Sealed version key state is bound to a different scope or seat".into());
        }
        Ok(session)
    }

    pub fn save(&self, directory: &Path, identity: &dyn IdentityProvider) -> Result<(), String> {
        open_store(directory, identity, self.scope)?
            .save_record(RECORD, self)
            .map_err(err)
    }

    pub fn delivery(&self, recipient: GroupRecipientId) -> Result<Delivery, String> {
        let reader = self
            .readers
            .get(&recipient)
            .ok_or("This reader is not in the version group")?;
        let frames = self
            .frames
            .get(reader.first_frame..)
            .ok_or("Reader's version history is absent")?;
        Ok(Delivery {
            scope: self.scope,
            person: reader.person,
            recipient,
            authority: self
                .authority
                .clone()
                .ok_or("The version's authority cut is absent")?,
            publisher: self.prekey.clone(),
            frames: frames
                .iter()
                .map(|dispatch| Control {
                    control: dispatch.control.clone(),
                    direct: dispatch.direct_for(recipient).cloned(),
                })
                .collect(),
            ciphertext: self.ciphertext.clone().ok_or("The sealed copy is absent")?,
        })
    }

    /// Invoke only after the current copy verifies and every surviving seat has
    /// acknowledged its durable replacement. Local and remote copies differ.
    pub fn retire_verified(&mut self) -> Result<(), String> {
        if !self.awaiting.is_empty() {
            return Ok(());
        }
        let mut session = self.session()?;
        if self.retired.is_empty() && session.epoch_count() <= 1 {
            return Ok(());
        }
        let newest = self
            .ciphertext
            .as_ref()
            .ok_or("The replacement copy is absent")?;
        let archive = session.open(newest).map_err(err)?;
        if Hash::of(&archive) != self.scope.capture {
            return Err("The replacement copy no longer verifies".into());
        }
        let ring =
            DataKeyring::from_bytes(&session.data_keyring_state().map_err(err)?).map_err(err)?;
        let epochs = ring
            .epoch_ids()
            .into_iter()
            .filter(|epoch| *epoch != newest.epoch)
            .collect::<Vec<_>>();
        session.forget_epochs(&epochs).map_err(err)?;
        self.session = session.to_bytes().map_err(err)?;
        self.retired.clear();
        let discard = self
            .readers
            .values()
            .map(|reader| reader.first_frame)
            .min()
            .unwrap_or(self.frames.len());
        self.frames.drain(..discard);
        for reader in self.readers.values_mut() {
            reader.first_frame -= discard;
        }
        Ok(())
    }
}

pub(super) fn copy_digest(ciphertext: &GroupCiphertext) -> Result<Hash, String> {
    to_canonical(ciphertext)
        .map(|bytes| Hash::of(&bytes))
        .map_err(err)
}

fn open_store(
    directory: &Path,
    identity: &dyn IdentityProvider,
    scope: KeptVersionScope,
) -> Result<SealedRecordStorage, String> {
    let id = scope.group_id();
    let salt = [b"turnstone.place.kept-version.store/v1\0".as_slice(), &id].concat();
    let key = identity.derive_secret(&salt).map_err(err)?;
    let path = super::place_secrets_dir(directory)
        .join("kept-versions")
        .join(blake3::Hash::from_bytes(id).to_hex().as_str());
    Ok(SealedRecordStorage::open_with_key(path, *key))
}

pub(super) fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

// Personae's sealed records use JSON. Keep the typed recipient and control
// ids as data, rather than using JSON object keys or dropping their fields.
mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
    use std::collections::BTreeMap;

    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map)
    }

    pub fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Ord + Deserialize<'de>,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let entries = Vec::<(K, V)>::deserialize(deserializer)?;
        let len = entries.len();
        let map: BTreeMap<_, _> = entries.into_iter().collect();
        if map.len() != len {
            return Err(de::Error::custom("duplicate sealed version record key"));
        }
        Ok(map)
    }
}
