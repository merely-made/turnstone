// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Kept copies (synthesis plan D57): the text a resident graph kept of a page,
//! opened in a Read tile that says it is a kept copy and not the live page.
//!
//! A copy is mounted at an internal address, `mere://kept-copy/<version>` with
//! the page's own address as its one `address` parameter, so the same page at
//! the same version is always the same address and so the same tile. The text
//! is held in memory for the session only; a tile restored without it shows
//! one plain line. Nothing here fetches: the engine accepts the internal
//! address and a document the host already built from the held text.

use std::collections::HashMap;

use crate::resident_graph::KeptCopy;

pub(crate) const ENGINE_ID: &str = "turnstone.kept-copy";
/// The mark the tile's identity bar leads with.
pub(crate) const EMBLEM: &str = "kept copy";
/// What a restored kept copy tile says when its text is not held.
pub(crate) const NOT_LOADED: &str =
    "This kept copy is not loaded. Search kept pages to open it again.";
pub(crate) const CONTENT_TYPE: &str = "text/plain; profile=kept-copy";

const PREFIX: &str = "mere://kept-copy/";

/// Which page, at which version, an internal address names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    /// The live page's address.
    pub address: String,
    pub version: String,
}

fn version_ok(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 128
        && version.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// The internal address of the kept copy of `address` at `version`.
pub(crate) fn address(address: &str, version: &str) -> Result<String, String> {
    if !version_ok(version) {
        return Err("The kept copy has no readable version.".into());
    }
    if address.trim().is_empty() {
        return Err("The kept copy has no page address.".into());
    }
    let mut url = url::Url::parse(&format!("{PREFIX}{version}"))
        .map_err(|_| "The kept copy has no readable version.".to_owned())?;
    url.query_pairs_mut().append_pair("address", address);
    Ok(url.into())
}

/// The page and version a kept-copy address names: `Ok(None)` for any other
/// address, an error for a malformed or non-canonical one.
pub(crate) fn parse_address(value: &str) -> Result<Option<Target>, String> {
    if !value.starts_with("mere://kept-copy") {
        return Ok(None);
    }
    let malformed = || "The kept copy address is malformed.".to_owned();
    let url = url::Url::parse(value).map_err(|_| malformed())?;
    if url.scheme() != "mere" || url.host_str() != Some("kept-copy") {
        return Ok(None);
    }
    let version = match url
        .path_segments()
        .map(Iterator::collect::<Vec<_>>)
        .as_deref()
    {
        Some([version]) => (*version).to_owned(),
        _ => return Err(malformed()),
    };
    let pairs: Vec<_> = url.query_pairs().collect();
    let [(name, original)] = pairs.as_slice() else {
        return Err(malformed());
    };
    if name != "address" {
        return Err(malformed());
    }
    let target = Target {
        address: original.to_string(),
        version,
    };
    if address(&target.address, &target.version)? != value {
        return Err(malformed());
    }
    Ok(Some(target))
}

/// The kept copies held this session, by internal address.
#[derive(Default)]
pub(crate) struct KeptCopies(HashMap<String, KeptCopy>);

impl KeptCopies {
    /// Hold `copy`, replacing the same page at the same version. Returns the
    /// address it is opened at.
    pub(crate) fn hold(&mut self, copy: KeptCopy) -> Result<String, String> {
        let address = address(&copy.address, &copy.version)?;
        self.0.insert(address.clone(), copy);
        Ok(address)
    }

    pub(crate) fn get(&self, address: &str) -> Option<&KeptCopy> {
        self.0.get(address)
    }
}

fn paragraph(text: &str) -> inker::Block {
    inker::Block::Paragraph {
        spans: vec![inker::InlineSpan::Text(text.to_owned())],
    }
}

/// The document a kept-copy tile shows: the title, the page's own address and
/// the kept text, or, when `copy` is not held, the one line that says so. The
/// page's address is written out and linked for the person to follow; nothing
/// follows it here.
pub(crate) fn document(internal: &str, copy: Option<&KeptCopy>) -> inker::EngineDocument {
    let mut blocks = Vec::new();
    let mut title = None;
    let mut label = None;
    match copy {
        None => blocks.push(paragraph(NOT_LOADED)),
        Some(copy) => {
            let heading = copy.title.clone().unwrap_or_else(|| copy.address.clone());
            blocks.push(inker::Block::Heading {
                level: 1,
                spans: vec![inker::InlineSpan::Text(heading.clone())],
            });
            blocks.push(paragraph(&format!("Kept copy of {}", copy.address)));
            blocks.extend(
                crate::saved_sources::display_parts(&copy.text)
                    .into_iter()
                    .map(paragraph),
            );
            blocks.push(inker::Block::Paragraph {
                spans: vec![inker::InlineSpan::Link {
                    url: copy.address.clone(),
                    title: Some("Open original address".into()),
                    spans: vec![inker::InlineSpan::Text("Open original address".into())],
                    predicate: None,
                }],
            });
            title = Some(heading);
            label = Some(copy.address.clone());
        },
    }
    inker::EngineDocument {
        address: internal.to_owned(),
        title,
        content_type: CONTENT_TYPE.into(),
        lang: None,
        provenance: inker::DocumentProvenance {
            source_kind: Some(ENGINE_ID.into()),
            canonical_uri: Some(internal.to_owned()),
            fetched_at: None,
            source_label: label,
        },
        trust: inker::DocumentTrustState::Unknown,
        diagnostics: Vec::new(),
        navigation: Default::default(),
        blocks,
    }
}

#[cfg(test)]
#[path = "kept_copies_tests.rs"]
mod tests;
