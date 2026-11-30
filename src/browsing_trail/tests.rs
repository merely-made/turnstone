// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use kernel::geometry::PortablePoint;
use kernel::graph::apply::{
    GraphDelta, add_node, apply_graph_delta, assert_relation, node_history_back,
    node_history_forward,
};
use kernel::graph::{Graph, NodeHistoryTransitionKind};
use kernel::graph::{NavigationTrigger, RelationClaim};
use kernel::workspace::ids as workspace_ids;

use super::*;

const SOURCE: &str = "https://trail.example/index";
const VISITED: &str = "https://trail.example/shared";
const FOLLOWUP: &str = "https://trail.example/next";
const SOURCE_ID: Uuid = Uuid::from_u128(11);
const FIRST_ID: Uuid = Uuid::from_u128(12);
const SECOND_ID: Uuid = Uuid::from_u128(13);
const IMPORT_FIXTURE: &str = "TURNSTONE_TEST_RDF_TRAIL_REOPEN";

fn fixture() -> Graph {
    let mut graph = Graph::new();
    let source = add_node(
        &mut graph,
        Some(SOURCE_ID),
        SOURCE.into(),
        PortablePoint::new(0.0, 0.0),
    );
    apply_graph_delta(
        &mut graph,
        GraphDelta::ReplayNavigateNodeById {
            node_id: SOURCE_ID,
            url: SOURCE.into(),
            transition: NodeHistoryTransitionKind::UrlTyped,
            timestamp_ms: 1_700_000_000_100,
            last_session_visited: 0,
        },
    );
    for (id, timestamp_ms) in [
        (FIRST_ID, 1_700_000_000_123),
        (SECOND_ID, 1_700_000_000_456),
    ] {
        let child = add_node(
            &mut graph,
            Some(id),
            VISITED.into(),
            PortablePoint::new(1.0, 1.0),
        );
        apply_graph_delta(
            &mut graph,
            GraphDelta::BranchHistory {
                child,
                parent: source,
            },
        );
        apply_graph_delta(
            &mut graph,
            GraphDelta::ReplayNavigateNodeById {
                node_id: id,
                url: VISITED.into(),
                transition: NodeHistoryTransitionKind::LinkClick,
                timestamp_ms,
                last_session_visited: 0,
            },
        );
        apply_graph_delta(
            &mut graph,
            GraphDelta::AppendTraversal {
                from: source,
                to: child,
                trigger: NavigationTrigger::LinkClick,
                timestamp_ms: Some(timestamp_ms),
            },
        );
        assert_relation(
            &mut graph,
            source,
            child,
            RelationClaim::of(workspace_ids::REL_ARRANGEMENT_FRAME_MEMBER),
        )
        .unwrap();
    }
    let second = graph.get_node_key_by_id(SECOND_ID).unwrap();
    // A second observation on the same endpoints and millisecond is a distinct
    // event too. An RDF set must not collapse identical payloads.
    apply_graph_delta(
        &mut graph,
        GraphDelta::AppendTraversal {
            from: source,
            to: second,
            trigger: NavigationTrigger::LinkClick,
            timestamp_ms: Some(1_700_000_000_456),
        },
    );
    apply_graph_delta(
        &mut graph,
        GraphDelta::ReplayNavigateNodeById {
            node_id: FIRST_ID,
            url: FOLLOWUP.into(),
            transition: NodeHistoryTransitionKind::LinkClick,
            timestamp_ms: 1_700_000_000_789,
            last_session_visited: 0,
        },
    );
    graph
}

fn clicks(graph: &Graph) -> Vec<(Uuid, Uuid, u64, NavigationTrigger)> {
    let mut events = Vec::new();
    for (_, from, to, payload) in graph.surface_relation_buckets() {
        for event in payload.traversal.iter().flat_map(|t| &t.traversals) {
            events.push((
                graph.get_node(from).unwrap().id,
                graph.get_node(to).unwrap().id,
                event.timestamp_ms,
                event.trigger,
            ));
        }
    }
    events.sort_by_key(|(from, to, at, _)| (*from, *to, *at));
    events
}

/// Inspect the saved graph and the independently reopened product exchange
/// from a headed browsing run. The caller supplies both product session IDs.
#[test]
#[ignore = "requires a headed browsing session and product CLI export/reopen"]
fn real_browsing_trail_product_acceptance() {
    let path = |name: &str| std::env::var_os(name).unwrap_or_else(|| panic!("missing {name}"));
    let session =
        |name: &str| SessionId::from_uuid(Uuid::parse_str(&std::env::var(name).unwrap()).unwrap());
    let source_profile = path("TURNSTONE_REAL_TRAIL_PROFILE");
    let fresh_profile = path("TURNSTONE_REAL_TRAIL_REOPEN_PROFILE");
    let source_id = session("TURNSTONE_REAL_TRAIL_SESSION");
    let fresh_id = session("TURNSTONE_REAL_TRAIL_REOPEN_SESSION");
    let source_url = std::env::var("TURNSTONE_REAL_TRAIL_SOURCE_URL").unwrap();
    let target_url = std::env::var("TURNSTONE_REAL_TRAIL_TARGET_URL").unwrap();
    let source =
        crate::session::load_session_graph(&session_dir(Path::new(&source_profile), source_id))
            .unwrap();
    let mut reopened =
        crate::session::load_session_graph(&session_dir(Path::new(&fresh_profile), fresh_id))
            .unwrap();
    assert_ne!(source_id, fresh_id);
    let source_member = source
        .nodes()
        .find(|(_, node)| node.url() == source_url)
        .unwrap()
        .1
        .id;
    let targets: Vec<_> = source
        .nodes()
        .filter(|(_, node)| node.url() == target_url)
        .map(|(_, node)| node.id)
        .collect();
    assert_eq!(
        targets.len(),
        2,
        "two distinct product surfaces must visit the target"
    );
    assert_ne!(targets[0], targets[1]);
    let events = clicks(&source);
    let matching: Vec<_> = events
        .iter()
        .filter(|(from, to, _, trigger)| {
            *from == source_member
                && targets.contains(to)
                && *trigger == NavigationTrigger::LinkClick
        })
        .collect();
    assert_eq!(matching.len(), 2);
    assert!(matching.iter().all(|event| event.2 > 0));
    assert_eq!(clicks(&reopened), events);
    let attribution = |graph: &Graph| {
        let mut rows: Vec<_> = graph
            .surface_relation_buckets()
            .flat_map(|(_, from, to, data)| {
                let from = graph.get_node(from).unwrap().id;
                let to = graph.get_node(to).unwrap().id;
                data.traversal.iter().flat_map(move |history| {
                    history.traversals.iter().map(move |event| {
                        (
                            from,
                            to,
                            event.id,
                            event.recorded_by.clone(),
                            event.browsing_session,
                        )
                    })
                })
            })
            .collect();
        rows.sort();
        rows
    };
    let recorded = attribution(&source);
    assert_eq!(recorded, attribution(&reopened));
    let mut event_ids = std::collections::HashSet::new();
    for (_, _, id, agent, browsing_session) in &recorded {
        assert!(event_ids.insert(*id));
        assert!(!agent.is_empty() && !browsing_session.is_nil());
    }
    assert_eq!(
        reopened.to_snapshot_at(0).navigation,
        source.to_snapshot_at(0).navigation
    );
    let memberships = |graph: &Graph| {
        let mut rows: Vec<_> = graph
            .arrangement_edges()
            .filter(|edge| edge.predicate == workspace_ids::REL_ARRANGEMENT_FRAME_MEMBER)
            .map(|edge| {
                (
                    graph.get_node(edge.from).unwrap().id,
                    graph.get_node(edge.to).unwrap().id,
                )
            })
            .collect();
        rows.sort();
        rows
    };
    let source_memberships = memberships(&source);
    assert_eq!(memberships(&reopened), source_memberships);
    for target in &targets {
        let key = reopened.get_node_key_by_id(*target).unwrap();
        assert_eq!(
            node_history_back(&mut reopened, key).as_deref(),
            Some(source_url.as_str())
        );
        assert_eq!(
            node_history_forward(&mut reopened, key).as_deref(),
            Some(target_url.as_str())
        );
    }
    let generic = mere::formats::serialize::to_trig(&source).unwrap();
    let contribution = mere::formats::serialize::from_trig(&generic, "real-trail-control").unwrap();
    let mut loss_control = Graph::new();
    kernel::rdf::apply_contribution(&mut loss_control, &contribution);
    assert_eq!(loss_control.to_snapshot_at(0).navigation.visit_count(), 0);
    assert!(clicks(&loss_control).is_empty());
    println!(
        "Two visits and link events survived fresh reopen; both walked. Generic TriG lost navigation."
    );
    assert!(
        !source_memberships.is_empty(),
        "the real session must contain authored frame membership"
    );
    for target in &targets {
        assert!(
            source_memberships
                .iter()
                .any(|(_, member)| member == target),
            "each visited surface must belong to a frame"
        );
    }
    assert!(
        source_memberships.iter().any(|(frame, member)| {
            *member == targets[0]
                && source_memberships
                    .iter()
                    .any(|(other_frame, other_member)| {
                        other_frame == frame && *other_member == targets[1]
                    })
        }),
        "both visited surfaces must share a frame"
    );
    println!("Both visited surfaces retained their authored frame memberships.");
}

#[test]
fn graphshell_rdf_browsing_trail_reopens_in_a_fresh_turnstone_store() {
    if let Some(path) = std::env::var_os(IMPORT_FIXTURE) {
        assert!(crate::offline::enabled());
        let root = Path::new(&path);
        command([
            "reopen".into(),
            root.join("trail.trig").into_os_string(),
            root.join("reopened").into_os_string(),
        ])
        .unwrap();
        let (app, _) = crate::app::App::boot(None);
        assert!(!app.session_load_refused());
        let graph = app.graph_runtimes.graph();
        assert_eq!(clicks(graph).len(), 3);
        for surface in [FIRST_ID, SECOND_ID] {
            let key = graph.get_node_key_by_id(surface).unwrap();
            assert_eq!(
                graph
                    .node_history_projection(key)
                    .entries
                    .first()
                    .map(String::as_str),
                Some(VISITED)
            );
        }
        return;
    }

    let profile = tempfile::tempdir().unwrap();
    let exchange = tempfile::tempdir().unwrap();
    let id = SessionId::new();
    let graph = fixture();
    let generic_rdf = mere::formats::serialize::to_trig(&graph).unwrap();
    let contribution = mere::formats::serialize::from_trig(&generic_rdf, "trail-baseline").unwrap();
    let mut generic_reopen = Graph::new();
    kernel::rdf::apply_contribution(&mut generic_reopen, &contribution);
    assert_eq!(generic_reopen.to_snapshot_at(0).navigation.visit_count(), 0);
    assert!(clicks(&generic_reopen).is_empty());
    println!("Generic TriG control reopened without visits or traversal events.");
    let session = session_dir(profile.path(), id);
    crate::session_graph_file::save(
        &session.join(pandect::session_graph_store::GRAPH_FILE),
        &graph,
    )
    .unwrap();
    let mut manifests = ManifestStore::with_root(sessions_root(profile.path()));
    manifests.insert(GraphSessionManifest::new(id, GraphId::new()));
    manifests.flush_dirty().unwrap();
    let trail = exchange.path().join("trail.trig");
    command([
        "export".into(),
        profile.path().as_os_str().into(),
        id.as_uuid().to_string().into(),
        trail.as_os_str().into(),
    ])
    .unwrap();
    drop(profile);
    let rdf = fs::read_to_string(&trail).unwrap();

    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .env("TURNSTONE_OFFLINE", "1")
        .env("TURNSTONE_ROOT", exchange.path().join("reopened"))
        .env("MERE_ROOT", exchange.path().join("family"))
        .env(IMPORT_FIXTURE, exchange.path())
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );

    println!("Fresh Turnstone process booted and adopted the imported trail.");
    let fresh = exchange.path().join("reopened");
    let manifests = load_manifests(&fresh);
    assert_eq!(manifests.len(), 1);
    let (reopened, manifest) = manifests.iter().next().unwrap();
    assert_ne!(reopened, id);
    assert_eq!(manifest.extension_get::<Uuid>(ORIGIN), Some(*id.as_uuid()));
    let mut restored = crate::session::load_session_graph(&session_dir(&fresh, reopened)).unwrap();

    assert_eq!(
        clicks(&restored),
        [
            (
                SOURCE_ID,
                FIRST_ID,
                1_700_000_000_123,
                NavigationTrigger::LinkClick
            ),
            (
                SOURCE_ID,
                SECOND_ID,
                1_700_000_000_456,
                NavigationTrigger::LinkClick
            ),
            (
                SOURCE_ID,
                SECOND_ID,
                1_700_000_000_456,
                NavigationTrigger::LinkClick
            ),
        ]
    );
    assert_eq!(
        restored.to_snapshot_at(0).navigation,
        graph.to_snapshot_at(0).navigation
    );
    let first = restored.get_node_key_by_id(FIRST_ID).unwrap();
    let second = restored.get_node_key_by_id(SECOND_ID).unwrap();
    let source = restored.get_node_key_by_id(SOURCE_ID).unwrap();
    for target in [first, second] {
        assert!(restored.arrangement_edges().any(|edge| edge.from == source
            && edge.to == target
            && edge.predicate == workspace_ids::REL_ARRANGEMENT_FRAME_MEMBER));
    }
    assert_eq!(
        restored.node_history_projection(first).entries,
        [VISITED, FOLLOWUP]
    );
    assert_eq!(restored.node_history_projection(second).entries, [VISITED]);
    assert_eq!(
        node_history_back(&mut restored, first).as_deref(),
        Some(VISITED)
    );
    assert_eq!(
        node_history_forward(&mut restored, first).as_deref(),
        Some(FOLLOWUP)
    );

    // Re-export through the public command to check the durable session
    // provenance and the RDF event/visit identities independently of Graph.
    let exported_again = exchange.path().join("again.trig");
    export(&fresh, reopened, &exported_again).unwrap();
    assert_eq!(fs::read_to_string(&exported_again).unwrap(), rdf);
    if let Some(directory) = std::env::var_os("TURNSTONE_TEST_RDF_TRAIL_EVIDENCE") {
        let directory = Path::new(&directory);
        fs::copy(&trail, directory.join("trail.trig")).unwrap();
        fs::copy(&exported_again, directory.join("reexport.trig")).unwrap();
    }
    let parsed = mere::formats::parse::parse_trig(&rdf, None).unwrap();
    let quads: Vec<_> = parsed.quads(mere::dataset::View::Live).collect();
    let scope = format!("urn:graphshell:browsing-trail:{}", id.as_uuid());
    let history = format!("urn:graphshell:browsing-history:{}", id.as_uuid());
    // Events and metrics sit in the workspace history graph, apart from the
    // trail graph (mere:engine-split D197).
    assert!(quads.iter().all(|q| {
        let graph = q.graph_name.to_string();
        graph == format!("<{scope}>") || graph == format!("<{history}>")
    }));
    let derived = "http://www.w3.org/ns/prov#wasDerivedFrom";
    let event_class = "<urn:graphshell:vocabulary:browsing-trail:1:Traversal>";
    let events: std::collections::BTreeSet<String> = quads
        .iter()
        .filter(|q| {
            q.predicate.as_str() == "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"
                && q.object.to_string() == event_class
        })
        .map(|q| q.subject.to_string())
        .collect();
    // Each event is named by its minted UUID (D195).
    assert_eq!(events.len(), 3);
    assert!(events.iter().all(|event| event.starts_with("<urn:uuid:")));
    let rows: Vec<_> = quads
        .iter()
        .filter(|q| q.predicate.as_str() == derived && events.contains(&q.subject.to_string()))
        .collect();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|q| {
        q.object.to_string() == format!("<{history}>")
            && q.graph_name.to_string() == format!("<{history}>")
    }));
    println!(
        "source session {}, reopened session {}, repeated surfaces ({FIRST_ID}, {SECOND_ID}), clicks {:?}, RDF quads {}",
        id.as_uuid(),
        reopened.as_uuid(),
        clicks(&restored),
        quads.len()
    );

    // A wrong source cannot be admitted under the original graph.
    let foreign = "urn:graphshell:browsing-trail:00000000-0000-0000-0000-000000000000";
    let old = format!("<{derived}> <{scope}>");
    assert!(rdf.contains(&old));
    let mut corrupt = rdf;
    corrupt = corrupt.replacen(&old, &format!("<{derived}> <{foreign}>"), 1);
    let bad = exchange.path().join("bad.trig");
    fs::write(&bad, corrupt).unwrap();
    let bad_profile = exchange.path().join("bad");
    assert!(reopen(&bad, &bad_profile).is_err());
    assert!(!bad_profile.exists());
}
