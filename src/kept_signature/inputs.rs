// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::Path;

use mere::ContextCache;
use serde_json::Value;

use super::Controller;

const MAX_INPUT_BYTES: u64 = 1024 * 1024;
const MAX_CONTEXTS: usize = 32;

type Documents = BTreeMap<String, String>;
const BUNDLE: [(&str, &str); 3] = [
    (
        "https://www.w3.org/ns/credentials/v2",
        include_str!("contexts/credentials-v2.jsonld"),
    ),
    (
        "https://www.w3.org/ns/credentials/examples/v2",
        include_str!("contexts/examples-v2.jsonld"),
    ),
    (
        "https://w3id.org/citizenship/v4rc1",
        include_str!("contexts/citizenship-v4rc1.jsonld"),
    ),
];

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct ContextSet(Documents);

impl ContextSet {
    pub fn bundled() -> Self {
        Self(
            BUNDLE
                .into_iter()
                .map(|(url, bytes)| (url.into(), bytes.into()))
                .collect(),
        )
    }

    pub fn local(path: &Path) -> Result<Self, String> {
        let mut set = Self::bundled();
        let documents: Documents = decode(&bounded_read(path)?)?;
        if documents.keys().any(|iri| set.0.contains_key(iri)) {
            return Err("The local set may add contexts for other addresses.".into());
        }
        set.0.extend(documents);
        set.validate()?;
        Ok(set)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if self.0.len() > MAX_CONTEXTS
            || self.0.values().map(String::len).sum::<usize>() as u64 > MAX_INPUT_BYTES
        {
            return Err("The offline context set exceeds its size limit.".into());
        }
        for (url, document) in &self.0 {
            oxrdf::NamedNode::new(url).map_err(|_| format!("Invalid context address {url}."))?;
            if decode::<Value>(document.as_bytes())?
                .get("@context")
                .is_none()
            {
                return Err(format!("The local document for {url} has no @context."));
            }
        }
        Ok(())
    }

    pub(super) fn cache(&self) -> ContextCache {
        self.0
            .iter()
            .fold(ContextCache::new(), |cache, (iri, text)| {
                cache.with(iri, text.as_bytes())
            })
    }
}

pub(crate) fn choose_controller(path: &Path, expected: Option<&str>) -> Result<Controller, String> {
    let bytes = bounded_read(path)?;
    let document: Value = decode(&bytes)?;
    let json = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    let id = document
        .get("id")
        .and_then(Value::as_str)
        .ok_or("The controller document needs a public id.")?;
    if expected.is_some_and(|did| did != id) {
        return Err("The controller document differs from the expected controller.".into());
    }
    Ok(Controller {
        expected: id.into(),
        json,
    })
}

fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|error| error.to_string())
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(io::Error::other(
            "The signature input exceeds its size limit.",
        ));
    }
    Ok(bytes)
}

fn bounded_read(path: &Path) -> Result<Vec<u8>, String> {
    read(path).map_err(|error| error.to_string())
}
