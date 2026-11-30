// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::Shell;

const QUOTE_LINK_ROOT: &str = "mere://reader-quotes/";

#[derive(Default)]
pub(super) struct SavedReaderQuotes {
    #[cfg(feature = "authoring")]
    pages: std::collections::HashMap<uuid::Uuid, QuotePage>,
}

#[cfg(not(feature = "authoring"))]
impl Shell {
    pub(super) fn handle_saved_reader_quote_link(&mut self, _: uuid::Uuid, href: &str) -> bool {
        let _ = &self.reader_quotes;
        href.starts_with(QUOTE_LINK_ROOT)
    }

    pub(super) fn poll_saved_reader_quotes(&mut self) {}
}

#[cfg(feature = "authoring")]
use {
    super::{
        NodeSessions,
        content_pool::ContentKey,
        reader_note_citations::{ReaderNoteCitation, ReaderNoteLookup},
    },
    crate::{saved_sources::Target, surface::SurfaceId},
    inker::{Block, EngineDocument, InlineSpan},
    mere_document_lanes::SmolwebDocumentSession,
    std::collections::HashMap,
    uuid::Uuid,
};

#[cfg(feature = "authoring")]
const LOOKUP_LINK: &str = "mere://reader-quotes/find";

#[cfg(feature = "authoring")]
#[derive(PartialEq, Eq)]
struct ReaderOwner {
    target: Target,
    controller: Uuid,
    generation: Uuid,
}

#[cfg(feature = "authoring")]
struct QuotePage {
    owner: ReaderOwner,
    lookup: Option<ReaderNoteLookup>,
    links: HashMap<String, ReaderNoteCitation>,
}

#[cfg(feature = "authoring")]
pub(super) fn with_quote_controls(
    mut document: EngineDocument,
    results: Vec<Block>,
) -> EngineDocument {
    let Some(index) = document
        .blocks
        .iter()
        .position(|block| matches!(block, Block::Quote { .. }))
    else {
        return document;
    };
    let prompt = link(
        LOOKUP_LINK.to_owned(),
        "What else quotes this passage?".into(),
    );
    document
        .blocks
        .splice(index + 1..index + 1, std::iter::once(prompt).chain(results));
    document
}

#[cfg(feature = "authoring")]
fn link(url: String, label: String) -> Block {
    Block::Paragraph {
        spans: vec![InlineSpan::Link {
            url,
            title: Some(label.clone()),
            spans: vec![InlineSpan::Text(label)],
            predicate: None,
        }],
    }
}

#[cfg(feature = "authoring")]
fn message(message: impl Into<String>) -> Block {
    Block::Paragraph {
        spans: vec![InlineSpan::Text(message.into())],
    }
}

#[cfg(feature = "authoring")]
impl Shell {
    pub(super) fn handle_saved_reader_quote_link(&mut self, node: Uuid, href: &str) -> bool {
        if !href.starts_with(QUOTE_LINK_ROOT) {
            return false;
        }
        let Some((owner, base)) = self.saved_reader_quote_owner(node) else {
            return true;
        };
        let offered = self
            .saved_reader_quote_session(node)
            .is_some_and(|session| {
                session
                    .document()
                    .document()
                    .outgoing_links()
                    .contains(&href)
            });
        if !offered {
            return true;
        }
        if href == LOOKUP_LINK {
            if self
                .reader_quotes
                .pages
                .get(&node)
                .is_some_and(|page| page.owner == owner && page.lookup.is_some())
            {
                return true;
            }
            self.reader_quotes.pages.remove(&node);
            match self.start_reader_note_lookup(&owner.target) {
                Ok(lookup) => {
                    let page = QuotePage {
                        owner,
                        lookup: Some(lookup),
                        links: HashMap::new(),
                    };
                    self.reader_quotes.pages.insert(node, page);
                    self.replace_saved_reader_quote_controls(
                        node,
                        base,
                        vec![message("Looking for notes…")],
                    );
                },
                Err(error) => {
                    self.replace_saved_reader_quote_controls(node, base, vec![message(error)])
                },
            }
        } else {
            let citation = self
                .reader_quotes
                .pages
                .get(&node)
                .filter(|page| page.owner == owner)
                .and_then(|page| page.links.get(href))
                .cloned();
            if let Some(citation) = citation {
                self.open_reader_note_citation(&owner.target, citation);
            }
        }
        true
    }

    pub(super) fn poll_saved_reader_quotes(&mut self) {
        let mut pages = std::mem::take(&mut self.reader_quotes.pages);
        pages.retain(|&node, page| {
            if page.owner.generation != self.app.source_capture_generation
                || Some(page.owner.controller) != self.content_sessions.admission(node)
            {
                return false;
            }
            let Some(lookup) = &mut page.lookup else {
                return true;
            };
            let Some(result) = self.poll_reader_note_lookup(lookup) else {
                return true;
            };
            let Some((owner, base)) = self.saved_reader_quote_owner(node) else {
                return false;
            };
            if owner != page.owner {
                return false;
            }
            page.lookup = None;
            let mut blocks = Vec::new();
            if result.interrupted {
                blocks.push(message("The search for attached notes could not finish."));
            } else if result.skipped != 0 {
                let noun = if result.skipped == 1 { "note" } else { "notes" };
                blocks.push(message(format!(
                    "{} attached {noun} could not be checked.",
                    result.skipped
                )));
            } else if result.rows.is_empty() {
                blocks.push(message(
                    "No attached notes in this graph quote this passage.",
                ));
            }
            blocks.extend(result.rows.into_iter().map(|citation| {
                let href = format!("{QUOTE_LINK_ROOT}use/{}", Uuid::new_v4());
                let label = format!("{} · Quote {}", citation.note_label, citation.ordinal);
                page.links.insert(href.clone(), citation);
                link(href, label)
            }));
            self.replace_saved_reader_quote_controls(node, base, blocks);
            true
        });
        self.reader_quotes.pages = pages;
    }

    fn saved_reader_quote_session(&self, node: Uuid) -> Option<&SmolwebDocumentSession> {
        self.content_sessions
            .session(&node)?
            .as_any_ref()
            .downcast_ref()
    }

    fn saved_reader_quote_owner(&self, node: Uuid) -> Option<(ReaderOwner, EngineDocument)> {
        let reader = self.app.saved_readers.get(&node)?;
        reader.target.selector.as_ref()?;
        if self.private_reader_waiting()
            || reader.request.is_some()
            || reader.error.is_some()
            || !self
                .app
                .content
                .facts(node)
                .is_some_and(|facts| facts.engine == crate::saved_sources::ENGINE_ID)
            || self
                .saved_reader_quote_session(node)?
                .document()
                .document()
                .address
                != reader.url
        {
            return None;
        }
        let base = self
            .app
            .held_saved_source_document(node, &reader.url, &reader.target)
            .ok()??;
        let owner = ReaderOwner {
            target: reader.target.clone(),
            controller: self.content_sessions.admission(node)?,
            generation: self.app.source_capture_generation,
        };
        Some((owner, base))
    }

    fn replace_saved_reader_quote_controls(
        &mut self,
        node: Uuid,
        base: EngineDocument,
        rows: Vec<Block>,
    ) {
        let document = with_quote_controls(base, rows);
        // Reading appearances own their scroll and typography. Update their
        // document in place so native panes that show this reader agree.
        let pool = &mut self.content_sessions.pool;
        let keys: Vec<_> = pool
            .keys()
            .copied()
            .filter(|key| match key {
                ContentKey::Node(owner) | ContentKey::Reader { node: owner, .. } => *owner == node,
            })
            .collect();
        for key in keys {
            let Some(session) = pool
                .content_mut(&key)
                .and_then(pelt_core::PeltContent::document_mut)
                .and_then(|controller| {
                    controller
                        .session_mut()
                        .as_any()
                        .downcast_mut::<SmolwebDocumentSession>()
                })
                .filter(|session| session.document().document().address == document.address)
            else {
                continue;
            };
            session.replace_document(document.clone());
            pool.invalidate_paint(&key);
            if let Some(host) = &self.host {
                let surface = match key {
                    ContentKey::Node(node) => SurfaceId::content(node),
                    ContentKey::Reader { appearance, .. } => appearance,
                };
                host.core().invalidate_surface(surface.0);
            }
        }
        self.request_redraw();
    }
}
