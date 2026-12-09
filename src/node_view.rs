// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The page an internal address (`about:`, `graphshell:`, `mere:`) shows when
//! nothing else claims it: the node's title and address, its text if it has
//! any, and its links out and in. The host builds the document from the graph;
//! [`NodeViewSessionEngine`] only presents what the host hands it.

use inker::{
    Block, DocumentProvenance, DocumentSession, EngineDocument, InlineSpan, SessionEngine,
    SessionError, SessionSpawnRequest,
};
use kernel::graph::{Graph, NodeKey};
use netrender::Scene;

use crate::shell::routing::ENGINE_GRAPHSHELL_INTERNAL;

/// The node view's content type, which the engine checks.
pub(crate) const CONTENT_TYPE: &str = "text/plain; profile=node-view";

impl crate::app::App {
    /// The node view for the member `node` at `address`, from the graph that
    /// holds it, or `None` when no graph does.
    pub(crate) fn node_view(&self, node: uuid::Uuid, address: &str) -> Option<EngineDocument> {
        let graph = self.graph_runtimes.graph_containing_member(node)?;
        let canvas = self.graph_runtimes.canvas(graph)?;
        let key = canvas.graph().get_node_key_by_id(node)?;
        Some(document(canvas.graph(), key, address))
    }
}

/// The node view of `key`, addressed as `address`.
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
    let outgoing = graph
        .projected_outgoing_relations(key)
        .map(|(other, _, relation)| (other, relation));
    blocks.extend(links(graph, "Links out", outgoing));
    let incoming = graph
        .projected_incoming_relations(key)
        .map(|(other, _, relation)| (other, relation));
    blocks.extend(links(graph, "Links in", incoming));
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

/// A heading and one row per neighbour and relation, sorted by title.
fn links<'a>(
    graph: &Graph,
    heading: &str,
    relations: impl Iterator<Item = (NodeKey, kernel::graph::RelationRef<'a>)>,
) -> Vec<Block> {
    let mut rows: Vec<(String, String, String)> = relations
        .filter_map(|(other, relation)| {
            let node = graph.get_node(other)?;
            let kinds: Vec<&str> = relation
                .payload()
                .held_assertions()
                .map(|statement| {
                    incipit::roster::relation_kind_label(&kernel::graph::RelationTerm::predicate(
                        &statement.predicate,
                    ))
                })
                .collect();
            Some((
                graph.node_display_label(other),
                node.url().to_string(),
                kinds.join(", "),
            ))
        })
        .collect();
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

/// Presents a node view the host built. It has no graph and no fetcher.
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
