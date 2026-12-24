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

fn headings(view: &EngineDocument) -> Vec<&str> {
    view.blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading { level: 2, spans } => match spans.as_slice() {
                [InlineSpan::Text(text)] => Some(text.as_str()),
                _ => None,
            },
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
    assert_eq!(headings(&view), ["Links out (1)", "Links in (1)"]);
    assert_eq!(link_urls(&view.blocks), ["mere://radio-map", "mere://maps"]);

    let lonely = document(&graph, radios, "mere://radio-map");
    assert_eq!(link_urls(&lonely.blocks), ["mere://field-notes"]);
}

#[test]
fn a_collection_lists_its_pages_first_and_once() {
    let mut graph = Graph::new();
    let page =
        |graph: &mut Graph, url: &str| add_node(graph, None, url.into(), PortablePoint::zero());
    let (tides, radios) = (
        page(&mut graph, "https://tides.test/"),
        page(&mut graph, "https://radios.test/"),
    );
    let reading = collections::create(&mut graph, uuid::Uuid::from_u128(9), "To read").unwrap();
    let address = graph.get_node(reading).unwrap().url().to_owned();
    let empty = document(&graph, reading, &address);
    assert_eq!(
        headings(&empty),
        ["Pages (0)", "Links out (0)", "Links in (0)"]
    );
    assert!(collections::add(&mut graph, reading, tides));
    assert!(collections::add(&mut graph, reading, radios));
    let _ = assert_relation(
        &mut graph,
        reading,
        tides,
        RelationClaim::of(core_ids::REL_CITES),
    );

    let view = document(&graph, reading, &address);
    assert_eq!(view.title.as_deref(), Some("To read"));
    assert_eq!(
        headings(&view),
        ["Pages (2)", "Links out (1)", "Links in (0)"]
    );
    assert_eq!(
        link_urls(&view.blocks),
        [
            "https://radios.test/",
            "https://tides.test/",
            "https://tides.test/"
        ]
    );
    assert_eq!(
        headings(&document(&graph, radios, "https://radios.test/")),
        ["Links out (0)", "Links in (1)"]
    );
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
