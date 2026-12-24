use super::*;
use crate::session_persistence::BlockedReplacement;
use kernel::graph::apply::add_node;
use mere::model::coverage::{CoverageLayer, CoverageLimit, CoverageNote};
use mere::model::resource_record::PersistedResourceFacet;
use pandect::{AcceptAll, FacetId};
use std::fs::File;

type State = SessionPersistence<PlacementProfile>;

const OPERATION: &str = "mere.alembic.evidence-brief.operation/v1";

fn session(root: &tempfile::TempDir) -> State {
    State::writable(root.path().into(), None).unwrap()
}

fn graph_of(pages: &[&str]) -> Graph {
    let mut graph = Graph::new();
    for page in pages {
        add_node(&mut graph, None, (*page).into(), Default::default());
    }
    graph
}

fn with_note(graph: &Graph, text: &str) -> Graph {
    let mut graph = graph.clone();
    let page = graph.nodes().next().unwrap().1.id;
    crate::graph_facets::edit_graph_facets(&mut graph, |facets| {
        facets.set(page, FacetId::new("test.note"), text.into(), &AcceptAll)
    })
    .unwrap()
    .unwrap();
    graph
}

fn with_operation(graph: &Graph) -> Graph {
    let mut snapshot = graph.to_snapshot_at(0);
    snapshot.resources[0].facets.push(PersistedResourceFacet {
        facet: OPERATION.into(),
        value_json: "{}".into(),
    });
    crate::materialize_snapshot(&snapshot, None).unwrap()
}

fn saved_pages(directory: &Path) -> Vec<String> {
    let graph = read_graph(directory).unwrap();
    let mut pages: Vec<_> = graph
        .nodes()
        .map(|(_, page)| page.url().to_owned())
        .collect();
    pages.sort();
    pages
}

fn saved_note(directory: &Path) -> Option<String> {
    let facets = pandect::load_node_facets(directory).unwrap()?;
    let note = FacetId::new("test.note");
    facets
        .iter()
        .find_map(|(_, facets)| facets.get(&note)?.as_str().map(str::to_owned))
}

fn facets_file(directory: &Path) -> PathBuf {
    pandect::node_facets_path(directory)
}

#[test]
fn a_save_keeps_its_placement_until_the_graph_is_replaced() {
    let root = tempfile::tempdir().unwrap();
    let placed = Some(PlacementProfile::RecordedStrataV1);
    let mut state = State::writable(root.path().into(), placed).unwrap();
    let saved = || {
        crate::session_graph_file::load_profiled_snapshot(&root.path().join(GRAPH_FILE))
            .unwrap()
            .unwrap()
            .placement
    };
    state.save_graph(root.path(), &Graph::new()).unwrap();
    assert_eq!(saved(), placed);
    state.clear_placement();
    state.save_graph(root.path(), &Graph::new()).unwrap();
    assert_eq!(saved(), None);
}

#[test]
fn refused_unbound_and_misplaced_sessions_write_nothing() {
    let (root, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut refused = State::refused(root.path().into(), "invalid input".into());
    refused.clear_placement();
    for state in [refused, State::Unbound, session(&other)] {
        let graph = graph_of(&["https://one.test/"]);
        assert!(state.next_order(root.path()).is_err());
        assert!(state.save_graph(root.path(), &graph).is_err());
        assert!(state.write_facets(root.path(), graph.facets(), 1).is_err());
        assert!(state.write_graph(root.path(), graph.into(), 1).is_err());
    }
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn page_records_that_cannot_be_written_leave_the_graph_file_alone() {
    let root = tempfile::tempdir().unwrap();
    let state = session(&root);
    state
        .save_graph(root.path(), &graph_of(&["https://one.test/"]))
        .unwrap();
    let before = std::fs::read(root.path().join(GRAPH_FILE)).unwrap();
    let next = with_note(&graph_of(&["https://two.test/"]), "kept");
    let blocked = BlockedReplacement::new(&facets_file(root.path()));
    assert!(state.save_graph(root.path(), &next).is_err());
    assert_eq!(
        std::fs::read(root.path().join(GRAPH_FILE)).unwrap(),
        before
    );
    blocked.restore();
    state.save_graph(root.path(), &next).unwrap();
    assert_eq!(saved_pages(root.path()), ["https://two.test/"]);
    assert_eq!(saved_note(root.path()).as_deref(), Some("kept"));
}

#[test]
fn an_older_save_never_replaces_a_newer_one() {
    let root = tempfile::tempdir().unwrap();
    let state = session(&root);
    let base = graph_of(&["https://one.test/"]);
    let older = state.next_order(root.path()).unwrap();
    let newer = state.next_order(root.path()).unwrap();
    let newest = state.next_order(root.path()).unwrap();
    let write = |graph: &Graph, order| {
        state
            .write_graph(root.path(), Arc::new(graph.clone()), order)
            .unwrap()
    };
    write(&with_note(&base, "newer"), newer);
    write(&with_note(&graph_of(&["https://old.test/"]), "older"), older);
    assert_eq!(saved_pages(root.path()), ["https://one.test/"]);
    assert_eq!(saved_note(root.path()).as_deref(), Some("newer"));

    let latest = state.next_order(root.path()).unwrap();
    state
        .write_facets(root.path(), with_note(&base, "latest").facets(), latest)
        .unwrap();
    let grown = graph_of(&["https://one.test/", "https://two.test/"]);
    write(&with_note(&grown, "stale"), newest);
    state
        .write_facets(root.path(), with_note(&base, "older").facets(), older)
        .unwrap();
    assert_eq!(
        saved_pages(root.path()),
        ["https://one.test/", "https://two.test/"]
    );
    assert_eq!(saved_note(root.path()).as_deref(), Some("latest"));
}

#[test]
fn the_last_written_graph_stands_in_for_its_files_only_while_they_are_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let state = session(&root);
    let graph = graph_of(&["https://one.test/"]);
    let file = root.path().join(GRAPH_FILE);
    let spoil = |keep_time: bool| {
        let was = std::fs::metadata(&file).unwrap();
        std::fs::write(&file, vec![b' '; was.len() as usize]).unwrap();
        let time = was.modified().unwrap();
        let later = time + std::time::Duration::from_secs(5);
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(if keep_time { time } else { later })
            .unwrap();
    };
    state.save_graph(root.path(), &graph).unwrap();
    spoil(true);
    state.save_graph(root.path(), &graph).unwrap();
    assert_eq!(saved_pages(root.path()), ["https://one.test/"]);

    let order = state.next_order(root.path()).unwrap();
    state
        .write_facets(root.path(), with_note(&graph, "since").facets(), order)
        .unwrap();
    spoil(true);
    state.save_graph(root.path(), &graph).unwrap();
    assert_eq!(saved_pages(root.path()), ["https://one.test/"]);

    spoil(false);
    assert!(state.save_graph(root.path(), &graph).is_err());
}

#[test]
fn a_save_that_would_lose_an_operation_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let state = session(&root);
    let file = root.path().join(GRAPH_FILE);
    let graph = graph_of(&["https://one.test/"]);
    let holding = with_operation(&graph);
    state.save_graph(root.path(), &holding).unwrap();
    let before = std::fs::read(&file).unwrap();
    for checked_against in ["the kept graph", "the files"] {
        assert!(
            state.save_graph(root.path(), &graph).is_err(),
            "{checked_against}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }
    state.save_graph(root.path(), &holding).unwrap();
}

#[test]
fn the_short_check_answers_like_the_full_one() {
    let plain = graph_of(&["https://one.test/"]);
    let grown = graph_of(&["https://one.test/", "https://two.test/"]);
    let holding = with_operation(&plain);
    let partial = |layer| {
        let mut graph = plain.clone();
        let limits = vec![CoverageLimit::new(layer, "test")];
        graph.set_known_coverage(CoverageNote { limits });
        graph
    };
    let graphs = [
        plain.clone(),
        grown,
        holding,
        partial(CoverageLayer::Residency),
        partial(CoverageLayer::Projection),
    ];
    for before in &graphs {
        for after in &graphs {
            assert_eq!(
                keep_operations(before, after).is_ok(),
                athanor::workshop_destination::preserve_graph_operations(before, after).is_ok()
            );
        }
    }
    assert!(keep_operations(&graphs[2], &graphs[0]).is_err());
}
