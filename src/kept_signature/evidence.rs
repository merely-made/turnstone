// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::{collections::BTreeMap, path::Path};

use muniment::{Backend, DirectoryBackend};
use serde::{Deserialize, Serialize};

use super::{ContextSet, Controller, Target};
use crate::trail_memory::SourceCustody;

const ORIGIN_CHOICES: &str = "signature-origin-choices-v1";

pub(super) struct Vault<B> {
    backend: B,
    limit: usize,
}

impl Vault<sporran::WalletSealedBackend<DirectoryBackend>> {
    pub fn open(path: &Path, custody: &SourceCustody, limit: usize) -> Result<Self, String> {
        let disk = DirectoryBackend::open(path).map_err(|error| error.to_string())?;
        Ok(Self {
            backend: sporran::WalletSealedBackend::with_sealer(disk, custody.sealer.clone()),
            limit,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct SelectedInputs {
    pub controller: Controller,
    pub context_revision: String,
}

impl SelectedInputs {
    pub fn digest(&self) -> Result<String, String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        Ok(eidetic::Hash::of(&bytes).to_hex())
    }
}

impl<B: Backend> Vault<B> {
    pub fn selected(&self, target: &Target) -> Result<Option<SelectedInputs>, String> {
        self.read(&selected_key(target))
    }

    pub fn retain_selected(&self, target: &Target, inputs: &SelectedInputs) -> Result<(), String> {
        self.write(&selected_key(target), inputs)
    }

    pub fn remembered(&self, origin: &str) -> Result<Option<Controller>, String> {
        Ok(self.origin_choices()?.remove(origin))
    }

    pub fn remember(&self, origin: &str, controller: &Controller) -> Result<(), String> {
        let mut choices = self.origin_choices()?;
        choices.insert(origin.into(), controller.clone());
        self.write(ORIGIN_CHOICES, &choices)
    }

    fn origin_choices(&self) -> Result<BTreeMap<String, Controller>, String> {
        Ok(self.read(ORIGIN_CHOICES)?.unwrap_or_default())
    }

    pub fn contexts(&self, revision: &str) -> Result<ContextSet, String> {
        let set: ContextSet = self
            .read(&context_key(revision))?
            .ok_or("The saved offline context set is unavailable.")?;
        set.validate()?;
        if set.cache().revision().to_hex() != revision {
            return Err("Saved context bytes do not match the recorded revision.".into());
        }
        Ok(set)
    }

    pub fn retain_contexts(&self, revision: &str, set: &ContextSet) -> Result<(), String> {
        let key = context_key(revision);
        if self.read::<ContextSet>(&key)?.is_none() {
            self.write(&key, set)?;
        } else {
            self.contexts(revision)?;
        }
        Ok(())
    }

    fn read<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        let Some(bytes) =
            pollster::block_on(self.backend.get(key)).map_err(|error| error.to_string())?
        else {
            return Ok(None);
        };
        if bytes.len() > self.limit {
            return Err("Saved signature inputs exceed the profile read limit.".into());
        }
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| error.to_string())
    }

    fn write<T: Serialize>(&self, key: &str, value: &T) -> Result<(), String> {
        let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
        if bytes.len() > self.limit {
            return Err("Signature inputs exceed the profile storage limit.".into());
        }
        pollster::block_on(self.backend.put(key, &bytes)).map_err(|error| error.to_string())
    }
}

fn selected_key(target: &Target) -> String {
    let selector = serde_json::to_vec(&(
        &target.source.key,
        target.source.request,
        &target.source.capture_hash,
        target.order,
    ))
    .expect("signature selector is serializable");
    format!(
        "signature-block-v1-{}",
        eidetic::Hash::of(&selector).to_hex()
    )
}

fn context_key(revision: &str) -> String {
    format!(
        "signature-context-v1-{}",
        eidetic::Hash::of(revision.as_bytes()).to_hex()
    )
}
