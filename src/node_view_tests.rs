// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use kernel::geometry::PortablePoint;
use kernel::graph::RelationClaim;
use kernel::graph::apply::{add_node, assert_relation};
use mere::profile::core::ids as core_ids;

fn link_urls(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::List { items, .. } => Some(items),
            _ => None,
        })
        .flatten()
        .flatten()
        .filter_map(|block| match block {
            Block::Paragraph { spans } => spans.iter().find_map(|span| match span {
                InlineSpan::Link { url, .. } => Some(url.clone()),
                _ => None,
            }),
            _ => None,
        })
        .collect()
}

#[test]
fn a_node_view_names_the_node_and_lists_its_links_both_ways() {
    let mut graph = Graph::new();
    let notes = add_node(
        &mut graph,
        None,
        "mere://field-notes".into(),
        PortablePoint::zero(),
    );
    let radios = add_node(
        &mut graph,
        None,
        "mere://radio-map".into(),
        PortablePoint::zero(),
    );
    let maps = add_node(
        &mut graph,
        None,
        "mere://maps".into(),
        PortablePoint::zero(),
    );
    let link = || RelationClaim::of(core_ids::REL_HYPERLINK);
    let _ = assert_relation(&mut graph, notes, radios, link());
    let _ = assert_relation(&mut graph, maps, notes, link());

    let view = document(&graph, notes, "mere://field-notes");
    assert_eq!(view.content_type, CONTENT_TYPE);
    assert_eq!(
        view.title.as_deref(),
        Some(graph.node_display_label(notes).as_str())
    );
    let headings: Vec<String> = view
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading { level: 2, spans } => match spans.as_slice() {
                [InlineSpan::Text(text)] => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(headings, ["Links out (1)", "Links in (1)"]);
    assert_eq!(link_urls(&view.blocks), ["mere://radio-map", "mere://maps"]);

    let lonely = document(&graph, radios, "mere://radio-map");
    assert_eq!(link_urls(&lonely.blocks), ["mere://field-notes"]);
}

#[test]
fn only_the_hosts_own_document_spawns_a_node_view() {
    let mut graph = Graph::new();
    let key = add_node(
        &mut graph,
        None,
        "mere://chords/one".into(),
        PortablePoint::zero(),
    );
    let view = document(&graph, key, "mere://chords/one");
    let request = || SessionSpawnRequest::new("mere://chords/one").with_viewport(600, 400);
    assert!(
        NodeViewSessionEngine.spawn(&request()).is_err(),
        "no body, no view"
    );
    let body = serde_json::to_string(&view).unwrap();
    assert!(
        NodeViewSessionEngine
            .spawn(&request().with_body(body.clone()))
            .is_ok()
    );
    let elsewhere = SessionSpawnRequest::new("mere://chords/two").with_body(body);
    assert!(
        NodeViewSessionEngine.spawn(&elsewhere).is_err(),
        "another address's view"
    );
}
