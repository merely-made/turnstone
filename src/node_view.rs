use incipit::collections;
use inker::{
    Block, DocumentProvenance, DocumentSession, EngineDocument, InlineSpan, SessionEngine,
    SessionError, SessionSpawnRequest,
};
use kernel::graph::{Graph, NodeKey, RelationRef};
use netrender::Scene;

use crate::session::web_facets::web_origin;
use crate::shell::routing::ENGINE_GRAPHSHELL_INTERNAL;
use mere::profile::core::ids;

pub(crate) const CONTENT_TYPE: &str = "text/plain; profile=node-view";
const MOST_PAGES: usize = 500;

impl crate::app::App {
    pub(crate) fn node_view(&self, node: uuid::Uuid, address: &str) -> Option<EngineDocument> {
        let graph = self.graph_runtimes.graph_containing_member(node)?;
        let canvas = self.graph_runtimes.canvas(graph)?;
        let key = canvas.graph().get_node_key_by_id(node)?;
        Some(document(canvas.graph(), key, address))
    }
}

pub(crate) fn document(graph: &Graph, key: NodeKey, address: &str) -> EngineDocument {
    let title = graph.node_display_label(key);
    let mut blocks = vec![
        Block::Heading {
            level: 1,
            spans: vec![InlineSpan::Text(title.clone())],
        },
        Block::Paragraph {
            spans: vec![InlineSpan::Code(address.to_string())],
        },
    ];
    if let Some(body) = graph.get_node(key).and_then(|node| node.body.as_deref()) {
        blocks.extend(
            body.split("\n\n")
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(|part| Block::Paragraph {
                    spans: vec![InlineSpan::Text(part.to_string())],
                }),
        );
    }
    let membership = kernel::workspace::iri(ids::REL_CONTAINMENT_COLLECTION_MEMBER);
    if collections::is_collection(graph, key) {
        let pages = collections::members(graph, key).into_iter();
        let pages = pages.filter_map(|page| link(graph, page, Vec::new()));
        blocks.extend(links("Pages", pages.collect()));
    }
    if let Some(origin) = address.strip_prefix(crate::app::sites::ADDRESS_PREFIX) {
        let pages = graph.nodes();
        let pages = pages.filter(|(_, node)| web_origin(node.url()).as_deref() == Some(origin));
        let mut pages: Vec<_> = pages.map(|(page, _)| page).collect();
        let more = pages.len().saturating_sub(MOST_PAGES);
        pages.truncate(MOST_PAGES);
        let pages = pages.into_iter();
        let pages = pages.filter_map(|page| link(graph, page, Vec::new()));
        blocks.extend(links("Pages on this map", pages.collect()));
        if more > 0 {
            blocks.push(Block::Paragraph {
                spans: vec![InlineSpan::Text(format!("And {more} more"))],
            });
        }
    }
    let outgoing = graph.projected_outgoing_relations(key);
    let outgoing = outgoing.filter_map(|(other, _, relation)| {
        let kinds = kinds(relation, |predicate| predicate != membership);
        (!kinds.is_empty()).then(|| link(graph, other, kinds))?
    });
    blocks.extend(links("Links out", outgoing.collect()));
    let incoming = graph.projected_incoming_relations(key);
    let incoming =
        incoming.filter_map(|(other, _, relation)| link(graph, other, kinds(relation, |_| true)));
    blocks.extend(links("Links in", incoming.collect()));
    EngineDocument {
        address: address.to_string(),
        title: Some(title),
        content_type: CONTENT_TYPE.to_string(),
        lang: None,
        provenance: DocumentProvenance {
            source_kind: Some(ENGINE_GRAPHSHELL_INTERNAL.to_string()),
            canonical_uri: Some(address.to_string()),
            ..Default::default()
        },
        trust: Default::default(),
        diagnostics: Vec::new(),
        navigation: Default::default(),
        blocks,
    }
}

fn kinds(relation: RelationRef<'_>, wanted: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let held = relation.payload().held_assertions();
    held.filter(|statement| wanted(&statement.predicate))
        .map(|statement| {
            incipit::roster::relation_kind_label(&kernel::graph::RelationTerm::predicate(
                &statement.predicate,
            ))
        })
        .collect()
}

fn link(graph: &Graph, page: NodeKey, kinds: Vec<&str>) -> Option<(String, String, String)> {
    let url = graph.get_node(page)?.url().to_owned();
    Some((graph.node_display_label(page), url, kinds.join(", ")))
}

fn links(heading: &str, mut rows: Vec<(String, String, String)>) -> Vec<Block> {
    rows.sort();
    rows.dedup();
    let mut blocks = vec![Block::Heading {
        level: 2,
        spans: vec![InlineSpan::Text(format!("{heading} ({})", rows.len()))],
    }];
    if rows.is_empty() {
        blocks.push(Block::Paragraph {
            spans: vec![InlineSpan::Text("None".into())],
        });
        return blocks;
    }
    blocks.push(Block::List {
        ordered: false,
        items: rows
            .into_iter()
            .map(|(title, url, kinds)| {
                let mut spans = vec![InlineSpan::Link {
                    url,
                    title: None,
                    spans: vec![InlineSpan::Text(title)],
                    predicate: None,
                }];
                if !kinds.is_empty() {
                    spans.push(InlineSpan::Text(format!(" · {kinds}")));
                }
                vec![Block::Paragraph { spans }]
            })
            .collect(),
    });
    blocks
}

pub(crate) struct NodeViewSessionEngine;

impl SessionEngine<Scene> for NodeViewSessionEngine {
    fn engine_id(&self) -> &str {
        ENGINE_GRAPHSHELL_INTERNAL
    }

    fn spawn(
        &self,
        request: &SessionSpawnRequest,
    ) -> Result<Box<dyn DocumentSession<Scene>>, SessionError> {
        let body = request.body.as_deref().ok_or_else(|| {
            SessionError::Unsupported("a node view needs the document the host built".into())
        })?;
        let document: EngineDocument = serde_json::from_str(body)
            .map_err(|error| SessionError::SpawnFailed(error.to_string()))?;
        if document.address != request.address || document.content_type != CONTENT_TYPE {
            return Err(SessionError::SpawnFailed(
                "node view identity differs from the request".into(),
            ));
        }
        let document = mere_document_lanes::SmolwebDocument::from_document_with_theme(
            document,
            mere_document_lanes::SmolwebTheme::System,
        );
        Ok(Box::new(mere_document_lanes::SmolwebDocumentSession::new(
            document,
            request.viewport,
        )))
    }
}

#[cfg(test)]
#[path = "node_view_tests.rs"]
mod tests;
