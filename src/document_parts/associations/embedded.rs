//! A data URL is the document, not just its location. Replace it everywhere
//! in the detached ledger, including both copies of a bound link endpoint.
//! Recover it only from an exact, still-present source in this graph.
use super::{Entry, Graph};
use std::collections::HashMap;

const PREFIX: &str = "urn:turnstone:embedded:blake3:";

pub(super) fn embedded(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("data:"))
}

pub(super) fn identity(url: &str) -> String {
    format!("{PREFIX}{}", blake3::hash(url.as_bytes()).to_hex())
}

fn addresses(records: &mut [Entry], mut visit: impl FnMut(&mut String)) {
    for entry in records {
        visit(&mut entry.address);
        let a = &mut entry.claim;
        visit(&mut a.subject.edition.resource);
        if let Some(t) = &mut a.object {
            visit(&mut t.edition.resource);
        }
        for bound in [&mut a.origin, &mut a.destination].into_iter().flatten() {
            visit(&mut bound.exact.edition.resource);
        }
    }
}

pub(super) fn detach(records: &mut [Entry]) {
    addresses(records, |url| {
        if embedded(url) {
            *url = identity(url);
        }
    });
}

pub(super) fn resolve(graph: &Graph, records: &mut [Entry]) {
    // Ordinary links require neither a graph scan nor a resource lookup.
    let mut sources = None;
    addresses(records, |url| {
        if url.starts_with(PREFIX) {
            let available = sources.get_or_insert_with(|| {
                graph
                    .nodes()
                    .map(|(_, node)| node.url())
                    .filter(|addr| embedded(addr))
                    .map(|addr| (identity(addr), addr))
                    .collect::<HashMap<_, _>>()
            });
            if let Some(source) = available.get(url.as_str()) {
                *url = (*source).to_owned();
            }
        }
    });
}

#[test]
fn embedded_bodies_stay_out_of_both_ends_and_rebind_only_to_exact_sources() {
    use super::super::{Job, Reading, Target, View, associations};
    use chirograph::document::{Edition, Part};
    use kernel::graph::apply;
    use uuid::Uuid;

    let mut graph = Graph::new();
    let mut view = View::default();
    let mut open = |url: &str| {
        let id = Uuid::new_v4();
        let key = apply::add_node(&mut graph, Some(id), url.into(), Default::default());
        let mut doc = Reading::new(Edition::new("local", url, "1", "text"));
        doc.push(None, Part::new("p", "text", "Text"));
        let target = Target::part(&doc.edition, "p");
        view.install(id, doc).unwrap();
        (key, id, target)
    };
    let (a, from, start) = open("data:text/plain,PRIVATE_A");
    let (b, to, end) = open("data:text/plain,PRIVATE_B");
    let edit =
        associations::edit(&graph, &view, from, Job::Link(start.clone(), end.clone())).unwrap();
    edit.apply(&mut graph).unwrap();
    let raw = super::ledger::held(&graph, super::FACET)
        .unwrap()
        .to_string();
    assert!(!raw.contains("PRIVATE_"));
    assert_eq!(
        associations::references_for(&graph, to).unwrap()[1].0.exact,
        start
    );
    super::ledger::restart(&mut graph, |g| {
        for key in [a, b] {
            apply::apply_graph_delta(g, apply::GraphDelta::RemoveNode { key });
        }
    });
    let (_, shown) = associations::browse_reference(&graph, None).unwrap();
    assert!(!shown.contains("PRIVATE_"));
    assert!(shown.contains(&identity(&start.edition.resource)));
    let different = Uuid::new_v4();
    apply::add_node(
        &mut graph,
        Some(different),
        "data:text/plain,PRIVATE_B2".into(),
        Default::default(),
    );
    assert!(
        associations::references_for(&graph, different)
            .unwrap()
            .is_empty()
    );
    let replacement = Uuid::new_v4();
    apply::add_node(
        &mut graph,
        Some(replacement),
        end.edition.resource.clone(),
        Default::default(),
    );
    let linked = associations::references_for(&graph, replacement).unwrap();
    assert_eq!(linked[0].0.exact, end);
    assert_eq!(
        linked[1].0.exact.edition.resource,
        identity(&start.edition.resource)
    );
}
