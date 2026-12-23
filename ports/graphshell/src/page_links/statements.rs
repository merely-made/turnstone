use std::collections::BTreeSet;

use genet_static_dom::StaticDocument;
use mere::ContextCache;
use mere::acquire::page_claims;
use oxrdf::{NamedOrBlankNode, Term};
use serde::{Deserialize, Serialize};
use url::Url;

use super::clipped;

pub const MAX_STATEMENTS: usize = 512;
const MAX_BLOCKS: usize = 64;

/// One statement from the data a page's author embedded in it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptStatement {
    pub block: u64,
    pub about: String,
    pub property: String,
    pub value: String,
    pub value_is_address: bool,
}

impl KeptStatement {
    /// The property's last word, such as `datePublished`.
    pub fn property_name(&self) -> &str {
        self.property
            .rsplit(['/', '#'])
            .find(|part| !part.is_empty())
            .unwrap_or(&self.property)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeptStatements {
    pub kept: Vec<KeptStatement>,
    pub total: usize,
    pub blocks: usize,
    /// Why a block could not be read, one entry a block.
    pub unread: Vec<String>,
}

fn unnamed(label: &str) -> String {
    format!("_:{label}")
}

pub(super) fn read(document: &StaticDocument, base: &Url) -> KeptStatements {
    let blocks = gather::extract_json_ld_blocks(document);
    let claims = page_claims::interpret(
        &ContextCache::full(),
        base.as_str(),
        blocks
            .iter()
            .take(MAX_BLOCKS)
            .map(|block| (block.document_order, block.dom_text.as_str())),
    );
    let mut read = KeptStatements {
        blocks: blocks.len(),
        unread: claims
            .diagnostics
            .iter()
            .map(|issue| clipped(&issue.message))
            .chain(
                blocks
                    .iter()
                    .skip(MAX_BLOCKS)
                    .map(|_| "The page holds too many blocks.".into()),
            )
            .collect(),
        ..KeptStatements::default()
    };
    let mut seen = BTreeSet::new();
    for block in &claims.blocks {
        for quad in &block.quads {
            let about = match &quad.subject {
                NamedOrBlankNode::NamedNode(node) => node.as_str().to_owned(),
                NamedOrBlankNode::BlankNode(node) => unnamed(node.as_str()),
            };
            let (value, value_is_address) = match &quad.object {
                Term::NamedNode(node) => (node.as_str().to_owned(), true),
                Term::BlankNode(node) => (unnamed(node.as_str()), false),
                Term::Literal(literal) => (clipped(literal.value()), false),
                other => (clipped(&other.to_string()), false),
            };
            let property = quad.predicate.as_str().to_owned();
            if !seen.insert((about.clone(), property.clone(), value.clone())) {
                continue;
            }
            read.total += 1;
            if read.kept.len() < MAX_STATEMENTS {
                read.kept.push(KeptStatement {
                    block: block.order,
                    about,
                    property,
                    value,
                    value_is_address,
                });
            }
        }
    }
    read
}
