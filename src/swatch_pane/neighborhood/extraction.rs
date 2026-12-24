use std::collections::BTreeSet;

use genet_static_dom::{StaticDocument, StaticNodeKind};
use graphshell_host::link_inspection::{ObservationLocator, ObservationSource, OccurrenceText};
use graphshell_host::page_markup::PageTree;
use mere::ContextCache;
use mere::acquire::markup::{ReadOptions, read};
use mere::acquire::page_claims::{PageClaims, Syntax};
use oxrdf::{NamedOrBlankNode, Term};
use url::Url;

use super::{Claim, MAX_CLAIMS, MAX_HTML_BYTES, Page};
use crate::content::FetchedDocument;
use crate::swatch_pane::validation::place_name;

/// What a page states in its scripts and in the attributes of its elements.
pub(crate) fn read_statements(
    document: &StaticDocument,
    address: &Url,
    options: &ReadOptions,
) -> PageClaims {
    read(
        &PageTree(document),
        address.as_str(),
        &ContextCache::full(),
        options,
    )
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
    page.label = gather::extract_title(&dom);
    let scripts = gather::extract_json_ld_blocks(&dom);
    page.scripts = scripts
        .iter()
        .map(|block| super::super::signature::Script {
            order: block.document_order,
            label: block
                .element_id
                .clone()
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| place_name([Syntax::JsonLd], block.document_order)),
        })
        .collect();
    let structured = read_statements(&dom, &address, &ReadOptions::default());
    let statements = statement_claims(&page.address, hash, &structured);
    // Links leave room for the statements, up to half.
    let max_links = MAX_CLAIMS - statements.len().min(MAX_CLAIMS / 2);
    for occurrence in gather::extract_link_occurrences(&dom) {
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
    page.data = Some(super::super::data_navigation::Document::new(base, scripts));
    let room = MAX_CLAIMS - page.claims.len();
    page.partial |= !structured.diagnostics.is_empty() || statements.len() > room;
    page.claims.extend(statements.into_iter().take(room));
    page.structured = Some(structured);
    page
}

/// The statements that connect two resources. If there are too many, the list ends soon after
/// `MAX_CLAIMS`.
fn statement_claims(page: &str, hash: &str, structured: &PageClaims) -> Vec<Claim> {
    let mut claims = Vec::new();
    let mut subjects = BTreeSet::new();
    for block in &structured.blocks {
        // Each script shows its subjects. Of a page's elements, the first one with a subject does.
        let script = (block.syntax == Syntax::JsonLd).then_some(block.order);
        let claim = |from: &str, to: &str, predicate: &str, named_graph| Claim {
            from: from.into(),
            to: to.into(),
            predicate: predicate.into(),
            source: page.into(),
            capture: hash.into(),
            acquisition: ObservationSource::Response,
            locator: ObservationLocator::Statement {
                syntax: block.syntax,
                order: block.order,
                named_graph,
            },
        };
        for quad in &block.quads {
            let (NamedOrBlankNode::NamedNode(from), Term::NamedNode(to)) =
                (&quad.subject, &quad.object)
            else {
                continue;
            };
            let (from, to) = (from.as_str(), to.as_str());
            if from != page && subjects.insert((block.syntax, script, from)) {
                claims.push(claim(page, from, "Contains statements about", None));
            }
            let named_graph =
                (!quad.graph_name.is_default_graph()).then(|| quad.graph_name.to_string());
            claims.push(claim(from, to, quad.predicate.as_str(), named_graph));
            if claims.len() > MAX_CLAIMS {
                return claims;
            }
        }
    }
    claims
}

pub(super) fn link_claim(
    occurrence: gather::LinkOccurrence,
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
