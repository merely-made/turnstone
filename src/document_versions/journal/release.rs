// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! One signed release targets exactly one claim. Reapplying the same
//! tombstone after interruption is safe. The live file is never touched.
use super::*;
use eidetic::custody::holds;
use pandect::document::policy::{Claim, Thinning};

#[derive(Serialize, Deserialize)]
pub(super) struct Released {
    request: Uuid,
    retained: Hash,
    signature: Vec<u8>,
}
fn message(claim: Hash) -> Result<Vec<u8>, String> {
    eidetic::pack::to_canonical(&("mere.release/v1", claim)).map_err(err)
}

impl Journal<'_> {
    pub(in crate::document_versions) fn release(&self, id: Uuid) -> Result<(), String> {
        let event = self.verified(id)?.ok_or("unknown claim")?.event;
        let mut db = &self.storage.db;
        if block_on(self.keys.owner(&mut db).status(id))? != State::Complete(event.root) {
            return Err("pending claim".into());
        }
        if !self.released(&event)? {
            let retained = event.event()?;
            let (_, sig) = self
                .keys
                .root
                .sign_derived(SALT, &message(retained)?)
                .map_err(err)?;
            self.write(
                &format!("release/{id}"),
                &Released {
                    request: id,
                    retained,
                    signature: sig.to_vec(),
                },
            )?;
        }
        if !self.released(&event)? {
            return Err("release acknowledgement lost".into());
        }
        let retained = event.event()?;
        block_on(holds::release_claim(
            &self.storage.db,
            self.keys.scope(),
            event.request.claimant,
            retained,
            Hash::of(&message(retained)?),
        ))
        .map_err(err)?;
        // This directory belongs exclusively to this writer. Native working
        // bases and unadmitted recovery inputs have their own bytes; staged
        // closures and all other live claims are counted by the ledger.
        block_on(holds::collect_released(
            &self.storage.db,
            self.keys.scope(),
            &[],
        ))
        .map_err(err)?;
        Ok(())
    }
    pub(super) fn released(&self, event: &Retained) -> Result<bool, String> {
        let id = event.request.id;
        let Some(release) = self.read::<Released>(&format!("release/{id}"))? else {
            return Ok(false);
        };
        if release.request != id
            || release.retained != event.event()?
            || event.request.claimant != self.keys.scope()
        {
            return Err("release outside claim authority".into());
        }
        let key = self
            .keys
            .root
            .derived_public_key(SALT)
            .map_err(err)?
            .to_bytes();
        let key = ed25519_dalek::VerifyingKey::from_bytes(&key).map_err(err)?;
        let sig = ed25519_dalek::Signature::from_slice(&release.signature).map_err(err)?;
        let bytes = message(release.retained)?;
        key.verify_strict(&bytes, &sig).map_err(err)?;
        Ok(true)
    }
    pub(super) fn thin(&self, doc: Uuid, at: u64, policy: &Thinning) -> Result<(), String> {
        let mut db = &self.storage.db;
        let owner = self.keys.owner(&mut db);
        let mut claims = Vec::new();
        let mut ids = BTreeMap::new();
        for id in block_on(owner.requests())? {
            if let State::Complete(root) = block_on(owner.status(id))?
                && let Some(signed) = self.verified(id)?
                && signed.event.binding.document == doc
                && signed.event.root == root
                && !self.released(&signed.event)?
            {
                let event = signed.event;
                let hash = event.event()?.to_hex();
                ids.insert(hash.clone(), id);
                claims.push(Claim {
                    domain: event.binding.domain,
                    document: doc,
                    claimant: self.keys.author(),
                    event: hash,
                    root,
                    at_ms: event.request.at_ms,
                    trigger: event.request.trigger,
                });
            }
        }
        for key in policy.releases(at, &claims)? {
            self.release(ids[&key])?;
        }
        Ok(())
    }
}
