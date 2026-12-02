// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::collections::BTreeSet;

use genet_static_dom::{StaticDocument, StaticNodeKind};
use graphshell_host::link_inspection::{ObservationLocator, ObservationSource, OccurrenceText};
use mere::{ContextCache, acquire::page_claims};
use oxrdf::{NamedOrBlankNode, Term};
use url::Url;

use super::{Claim, MAX_CLAIMS, MAX_HTML_BYTES, Page};
use crate::content::FetchedDocument;

/// Which page-carried JSON-LD scripts a processor call consumes.
///
/// Fleece always retains every script first. The caller then chooses the
/// document-processing policy: kept-page claims use `All` so every retained
/// assertion keeps its source block, while JSON-LD HTML processing can select
/// the first script or one fragment-targeted script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JsonLdScriptSelection {
    First,
    All,
    Targeted(String),
}

impl JsonLdScriptSelection {
    /// Apply HTML Content Algorithms selection options. A fragment target
    /// takes precedence over `extractAllScripts` and is percent-decoded before
    /// it is compared with script element IDs.
    pub(crate) fn for_html_options(
        target_fragment: Option<&str>,
        extract_all_scripts: bool,
    ) -> Self {
        if let Some(fragment) = target_fragment {
            Self::Targeted(crate::download::percent_decode(fragment))
        } else if extract_all_scripts {
            Self::All
        } else {
            Self::First
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JsonLdScriptSelectionError {
    NoMatchingScript,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JsonLdProcessingStrictness {
    /// Preserve page blocks and their per-block diagnostics for kept evidence.
    PreserveDiagnostics,
    /// Stop when HTML selection or JSON-LD parsing cannot produce a result.
    Strict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum JsonLdHtmlError {
    NoMatchingScript,
    InvalidScriptElement { order: u64 },
    Processing { order: u64, message: String },
}

pub(crate) struct JsonLdHtmlResult {
    pub blocks: Vec<fleece::EmbeddedJsonLdBlock>,
    pub claims: page_claims::PageClaims,
}

pub(crate) fn extract_json_ld_blocks(
    document: &StaticDocument,
    selection: &JsonLdScriptSelection,
) -> Result<Vec<fleece::EmbeddedJsonLdBlock>, JsonLdScriptSelectionError> {
    let blocks = fleece::extract_json_ld_blocks(document);
    match selection {
        JsonLdScriptSelection::All => Ok(blocks),
        JsonLdScriptSelection::First => blocks
            .into_iter()
            .next()
            .map(|block| vec![block])
            .ok_or(JsonLdScriptSelectionError::NoMatchingScript),
        JsonLdScriptSelection::Targeted(id) => blocks
            .into_iter()
            .find(|block| block.element_id.as_deref() == Some(id))
            .map(|block| vec![block])
            .ok_or(JsonLdScriptSelectionError::NoMatchingScript),
    }
}

/// Extract and interpret page JSON-LD using the common Fleece-to-Mere path.
/// Strict consumers surface selection/parser errors; kept-page consumers keep
/// valid sibling blocks and their diagnostics for evidence.
pub(crate) fn process_html_json_ld(
    document: &StaticDocument,
    base: &Url,
    selection: &JsonLdScriptSelection,
    strictness: JsonLdProcessingStrictness,
) -> Result<JsonLdHtmlResult, JsonLdHtmlError> {
    let blocks = extract_json_ld_blocks(document, selection)
        .map_err(|_| JsonLdHtmlError::NoMatchingScript)?;
    if strictness == JsonLdProcessingStrictness::Strict {
        if let Some(block) = blocks
            .iter()
            .find(|block| matches!(block.parse, fleece::JsonLdParseStatus::InvalidJson))
        {
            return Err(JsonLdHtmlError::InvalidScriptElement {
                order: block.document_order,
            });
        }
    }
    let claims = if strictness == JsonLdProcessingStrictness::Strict
        && matches!(selection, JsonLdScriptSelection::All)
    {
        // The HTML algorithm's extractAllScripts option produces one JSON-LD
        // array of script documents. Parsing each script as an independent
        // document changes top-level `@graph` semantics, so strict processing
        // must retain the array boundary. Kept-page storage intentionally
        // follows the separate PreserveDiagnostics path above.
        let mut values = Vec::new();
        for block in &blocks {
            let value = serde_json::from_str::<serde_json::Value>(&block.dom_text)
                .expect("Fleece marked each selected JSON script as valid JSON");
            if let serde_json::Value::Array(items) = value {
                values.extend(items);
            } else {
                values.push(value);
            }
        }
        let combined = serde_json::to_string(&values)
            .expect("valid JSON values serialize as one JSON-LD array");
        let order = blocks.first().map_or(0, |block| block.document_order);
        page_claims::interpret(
            &ContextCache::full(),
            base.as_str(),
            std::iter::once((order, combined.as_str())),
        )
    } else {
        interpret_blocks(&blocks, base)
    };
    if strictness == JsonLdProcessingStrictness::Strict
        && let Some(diagnostic) = claims.diagnostics.first()
    {
        return Err(JsonLdHtmlError::Processing {
            order: diagnostic.order,
            message: diagnostic.message.clone(),
        });
    }
    Ok(JsonLdHtmlResult { blocks, claims })
}

pub(crate) fn document_base(document: &StaticDocument, address: &Url) -> Url {
    let mut pending = vec![document.document_node()];
    while let Some(id) = pending.pop() {
        let node = document.node(id);
        if let StaticNodeKind::Element { name, attrs, .. } = node.kind()
            && &*name.ns == "http://www.w3.org/1999/xhtml"
            && &*name.local == "base"
            && let Some(href) = attrs
                .iter()
                .find(|attr| attr.name.ns.is_empty() && &*attr.name.local == "href")
        {
            return address
                .join(&href.value)
                .unwrap_or_else(|_| address.clone());
        }
        pending.extend(node.children().iter().rev().copied());
    }
    address.clone()
}

pub(super) fn extract(document: &FetchedDocument, hash: &str) -> Page {
    let Some(address) = document
        .effective_url
        .as_deref()
        .and_then(|value| Url::parse(value).ok())
    else {
        return Page {
            partial: true,
            ..Page::default()
        };
    };
    let mut page = Page {
        address: address.to_string(),
        capture_hash: hash.into(),
        ..Page::default()
    };
    if document.body.len() > MAX_HTML_BYTES {
        page.partial = true;
        return page;
    }
    let dom = StaticDocument::parse(&document.body);
    let base = document_base(&dom, &address);
    page.label = fleece::extract_title(&dom);
    let extracted = process_html_json_ld(
        &dom,
        &base,
        &JsonLdScriptSelection::All,
        JsonLdProcessingStrictness::PreserveDiagnostics,
    )
    .expect("all-script selection accepts an empty document");
    let blocks = &extracted.blocks;
    page.scripts = blocks.iter().map(|block| {
        super::super::signature::Script {
            order: block.document_order,
            label: block.element_id.clone().filter(|id| !id.is_empty())
                .unwrap_or_else(|| format!("JSON-LD block {}", block.document_order + 1)),
        }
    }).collect();
    let max_links = if blocks.is_empty() {
        MAX_CLAIMS
    } else {
        MAX_CLAIMS / 2
    };
    for occurrence in fleece::extract_link_occurrences(&dom) {
        if page.claims.len() == max_links {
            page.partial = true;
            break;
        }
        page.claims.extend(link_claim(
            occurrence,
            &base,
            &page.address,
            hash,
            ObservationSource::Response,
        ));
    }
    let structured = extracted.claims;
    page.partial |= !structured.diagnostics.is_empty();
    project_structured_claims(&mut page, hash, &structured);
    page.structured = Some(structured);
    page
}

pub(crate) fn interpret_blocks(
    blocks: &[fleece::EmbeddedJsonLdBlock],
    base: &Url,
) -> page_claims::PageClaims {
    page_claims::interpret(
        &ContextCache::full(),
        base.as_str(),
        blocks
            .iter()
            .map(|block| (block.document_order, block.dom_text.as_str())),
    )
}

fn project_structured_claims(page: &mut Page, hash: &str, structured: &page_claims::PageClaims) {
    for block in &structured.blocks {
        if page.claims.len() == MAX_CLAIMS {
            page.partial = true;
            break;
        }
        let mut subjects = BTreeSet::new();
        for quad in &block.quads {
            let (NamedOrBlankNode::NamedNode(from), Term::NamedNode(to)) =
                (&quad.subject, &quad.object)
            else {
                continue;
            };
            if page.claims.len() == MAX_CLAIMS {
                page.partial = true;
                break;
            }
            if from.as_str() != page.address && subjects.insert(from.as_str().to_owned()) {
                page.claims.push(Claim {
                    from: page.address.clone(),
                    to: from.as_str().into(),
                    predicate: "Contains statements about".into(),
                    source: page.address.clone(),
                    capture: hash.into(),
                    acquisition: ObservationSource::Response,
                    locator: ObservationLocator::JsonLd {
                        order: block.order,
                        named_graph: None,
                    },
                });
            }
            if page.claims.len() == MAX_CLAIMS {
                page.partial = true;
                break;
            }
            page.claims.push(Claim {
                from: from.as_str().into(),
                to: to.as_str().into(),
                predicate: quad.predicate.as_str().into(),
                source: page.address.clone(),
                capture: hash.into(),
                acquisition: ObservationSource::Response,
                locator: ObservationLocator::JsonLd {
                    order: block.order,
                    named_graph: (!quad.graph_name.is_default_graph())
                        .then(|| quad.graph_name.to_string()),
                },
            });
        }
    }
}

pub(super) fn link_claim(
    occurrence: fleece::LinkOccurrence,
    base: &Url,
    source: &str,
    capture: &str,
    acquisition: ObservationSource,
) -> Option<Claim> {
    let target = web_target(base, &occurrence.link.href)?;
    Some(Claim {
        from: source.into(),
        to: target.to_string(),
        predicate: "Links to".into(),
        source: source.into(),
        capture: capture.into(),
        acquisition,
        locator: ObservationLocator::Hyperlink {
            order: occurrence.document_order,
            href: occurrence.link.href,
            rel: occurrence.link.rel,
            text: occurrence.link.text,
            anchor: occurrence.anchor.map(|anchor| OccurrenceText {
                start: anchor.position.start,
                end: anchor.position.end,
                prefix: anchor.quote.prefix,
                exact: anchor.quote.exact,
                suffix: anchor.quote.suffix,
            }),
        },
    })
}

fn web_target(base: &Url, href: &str) -> Option<Url> {
    let target = base.join(href).ok()?;
    matches!(
        target.scheme(),
        "http" | "https" | "gemini" | "ipfs" | "ipns"
    )
    .then_some(target)
}

pub(super) fn excerpt(text: &str) -> String {
    let mut chars = text.chars();
    let mut label: String = chars.by_ref().take(120).collect();
    if chars.next().is_some() {
        label.push('…');
    }
    label
}
