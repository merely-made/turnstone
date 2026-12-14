// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Kept copies (synthesis plan D57): the text a resident graph kept of a page,
//! opened in a Read tile that says it is a kept copy and not the live page.
//!
//! A copy is mounted at an internal address, `mere://kept-copy/<version>` with
//! the page's own address and the resident domain whose graph kept it as its
//! two parameters, in that order, so the same page at the same version in the
//! same graph is always the same address and so the same tile. The text is
//! held in memory for the session only; a tile restored without it asks the
//! resident for it again (D61) and, when that fails, says why. Nothing here
//! fetches: the engine accepts the internal address and a document the host
//! already built from the held or re-read text.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use crate::resident_graph::{KeptCopy, Unread};

pub(crate) const ENGINE_ID: &str = "turnstone.kept-copy";
/// The mark the tile's identity bar leads with.
pub(crate) const EMBLEM: &str = "kept copy";
/// What a tile says when the resident that kept the page could not be reached;
/// the reason follows on its own line.
pub(crate) const UNREACHED: &str =
    "The resident that kept this page could not be reached. Reload to try again.";
/// What a tile says when the resident answered without that version of the page.
pub(crate) const GONE: &str = "The resident no longer holds this version of the page. Search kept pages to open what it holds now.";
/// Added when the resident's read limit left kept material out of the answer.
pub(crate) const PARTIAL: &str = "The resident's read limit excluded some kept material.";
pub(crate) const CONTENT_TYPE: &str = "text/plain; profile=kept-copy";

const PREFIX: &str = "mere://kept-copy/";

/// Which page, at which version, kept by which resident graph, an internal
/// address names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    /// The live page's address.
    pub address: String,
    pub version: String,
    /// The resident domain whose graph kept the page.
    pub domain: String,
}

fn version_ok(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 128
        && version.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// The internal address of the kept copy of `address` at `version`, kept by
/// the graph of resident `domain`.
pub(crate) fn address(address: &str, version: &str, domain: &str) -> Result<String, String> {
    if !version_ok(version) {
        return Err("The kept copy has no readable version.".into());
    }
    if address.trim().is_empty() {
        return Err("The kept copy has no page address.".into());
    }
    if domain.trim().is_empty() {
        return Err("The kept copy names no resident.".into());
    }
    let mut url = url::Url::parse(&format!("{PREFIX}{version}"))
        .map_err(|_| "The kept copy has no readable version.".to_owned())?;
    url.query_pairs_mut()
        .append_pair("address", address)
        .append_pair("domain", domain);
    Ok(url.into())
}

/// The page, version and resident a kept-copy address names: `Ok(None)` for any other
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
    let [(first, original), (second, domain)] = pairs.as_slice() else {
        return Err(malformed());
    };
    if first != "address" || second != "domain" {
        return Err(malformed());
    }
    let target = Target {
        address: original.to_string(),
        version,
        domain: domain.to_string(),
    };
    if address(&target.address, &target.version, &target.domain)? != value {
        return Err(malformed());
    }
    Ok(Some(target))
}

/// The kept copies held this session, by internal address, why a copy the
/// resident was asked for could not be read, and which tiles are waiting on a
/// read that is running.
#[derive(Default)]
pub(crate) struct KeptCopies {
    held: HashMap<String, KeptCopy>,
    unread: HashMap<String, Unread>,
    /// The tiles waiting on each address whose read is running.
    waiting: HashMap<String, Vec<uuid::Uuid>>,
    /// Tiles a failed read has just answered: each is shown the reason once.
    /// A later spawn of the same tile asks the resident again.
    served: HashSet<(String, uuid::Uuid)>,
}

impl KeptCopies {
    /// Hold `copy`, replacing the same page at the same version. Returns the
    /// address it is opened at.
    pub(crate) fn hold(&mut self, copy: KeptCopy) -> Result<String, String> {
        let address = address(&copy.address, &copy.version, &copy.domain)?;
        self.unread.remove(&address);
        self.held.insert(address.clone(), copy);
        Ok(address)
    }

    pub(crate) fn get(&self, address: &str) -> Option<&KeptCopy> {
        self.held.get(address)
    }

    /// Why the last read for `address` failed, until it is read again.
    #[cfg(test)]
    pub(crate) fn unread(&self, address: &str) -> Option<&Unread> {
        self.unread.get(address)
    }

    /// Take what a read for the internal `address` came back with: hold the
    /// copy, or remember why there is none. A copy that does not belong at
    /// `address` is remembered as a failure, never held.
    pub(crate) fn settle(&mut self, address: &str, result: Result<KeptCopy, Unread>) {
        match result {
            Ok(copy) => match self.hold(copy) {
                Ok(held) if held == address => {},
                Ok(held) => {
                    self.held.remove(&held);
                    self.unread
                        .insert(address.to_owned(), Unread::Unreached(MISMATCH.into()));
                },
                Err(reason) => {
                    self.unread
                        .insert(address.to_owned(), Unread::Unreached(reason));
                },
            },
            Err(unread) => {
                self.held.remove(address);
                self.unread.insert(address.to_owned(), unread);
            },
        }
    }

    /// `node` waits for the text of `address`. True when no read for
    /// `address` is running: the caller starts one, and the reason the last
    /// read failed is dropped.
    pub(crate) fn wait(&mut self, address: &str, node: uuid::Uuid) -> bool {
        self.served.remove(&(address.to_owned(), node));
        let entry = self.waiting.entry(address.to_owned());
        let start = matches!(entry, Entry::Vacant(_));
        let nodes = entry.or_default();
        if !nodes.contains(&node) {
            nodes.push(node);
        }
        if start {
            self.unread.remove(address);
        }
        start
    }

    /// The read for `address` is over and settled: the tiles that waited on
    /// it. When it failed each is owed the reason once (see `served`).
    pub(crate) fn finish(&mut self, address: &str) -> Vec<uuid::Uuid> {
        let nodes = self.waiting.remove(address).unwrap_or_default();
        if self.unread.contains_key(address) {
            self.served
                .extend(nodes.iter().map(|node| (address.to_owned(), *node)));
        }
        nodes
    }

    /// The reason `node` is owed for `address`, once.
    pub(crate) fn serve(&mut self, address: &str, node: uuid::Uuid) -> Option<&Unread> {
        self.served.remove(&(address.to_owned(), node)).then_some(())?;
        self.unread.get(address)
    }
}

const MISMATCH: &str = "The resident answered with a different page.";

/// What a kept-copy tile shows: held text, or why there is none.
pub(crate) enum Shown<'a> {
    Copy(&'a KeptCopy),
    Unread(&'a Unread),
}

fn paragraph(text: &str) -> inker::Block {
    inker::Block::Paragraph {
        spans: vec![inker::InlineSpan::Text(text.to_owned())],
    }
}

fn original_link(address: &str) -> inker::Block {
    inker::Block::Paragraph {
        spans: vec![inker::InlineSpan::Link {
            url: address.to_owned(),
            title: Some("Open original address".into()),
            spans: vec![inker::InlineSpan::Text("Open original address".into())],
            predicate: None,
        }],
    }
}

/// The lines that say why the resident gave no text.
fn unread_lines(unread: &Unread) -> Vec<String> {
    match unread {
        Unread::Unreached(reason) => vec![UNREACHED.into(), reason.clone()],
        Unread::Missing { partial: false } => vec![GONE.into()],
        Unread::Missing { partial: true } => vec![GONE.into(), PARTIAL.into()],
    }
}

/// The document a kept-copy tile shows: the title, the page's own address and
/// the kept text, or, when there is none, the lines that say why. The page's
/// address is written out and linked for the person to follow; nothing
/// follows it here.
pub(crate) fn document(internal: &str, shown: Shown<'_>) -> inker::EngineDocument {
    let mut blocks = Vec::new();
    let (title, label) = match shown {
        Shown::Copy(copy) => {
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
            blocks.push(original_link(&copy.address));
            (Some(heading), Some(copy.address.clone()))
        },
        Shown::Unread(unread) => {
            let page = match parse_address(internal) {
                Ok(Some(target)) => target.address,
                _ => internal.to_owned(),
            };
            blocks.push(inker::Block::Heading {
                level: 1,
                spans: vec![inker::InlineSpan::Text(page.clone())],
            });
            blocks.push(paragraph(&format!("Kept copy of {page}")));
            blocks.extend(unread_lines(unread).iter().map(|line| paragraph(line)));
            blocks.push(original_link(&page));
            (Some(page.clone()), Some(page))
        },
    };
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
