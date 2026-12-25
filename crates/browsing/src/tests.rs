use kernel::graph::{CapturedDelta, Graph, replay_captured_deltas_onto};
use serde_json::{Value, json};
use uuid::Uuid;

use super::records::{BIN, CLIP, SESSION};
use super::*;

const PAGE: Uuid = Uuid::from_u128(1);

fn page(facets: &[(&str, Value)]) -> Graph {
    let mut edits = vec![CapturedDelta::ReplayAddNodeWithIdIfMissing {
        id: PAGE.to_string(),
        url: "https://page.test/".into(),
        position: [0.0, 0.0],
    }];
    edits.extend(
        facets
            .iter()
            .map(|(facet, value)| CapturedDelta::ReplaySetNodeFacetById {
                node_id: PAGE.to_string(),
                facet: (*facet).into(),
                value_json: value.to_string(),
            }),
    );
    let mut graph = Graph::new();
    replay_captured_deltas_onto(&mut graph, edits);
    graph
}

fn with(key: &str, body: Value) -> Result<(), String> {
    let mut graph = page(&[]);
    let records = Records([(key.to_string(), body)].into());
    VOCABULARY.write(&mut graph, &records)?;
    validate(&graph)
}

fn clip(content: u8) -> Value {
    let reference = json!({ "content": vec![content; 32], "bytes": 3 });
    json!({ "changed_at_ms": 1, "parts": [{ "hash": "07".repeat(32), "reference": reference }] })
}

#[test]
fn what_belongs_to_a_device_is_refused_and_left_out_of_the_shared_part() {
    for facet in DEVICE_FACETS {
        let graph = page(&[(facet, json!("private")), ("later.version", json!(1))]);
        assert!(validate(&graph).unwrap_err().contains(facet));
        let shared = shared_part(&graph).unwrap();
        validate(&shared).unwrap();
        assert!(
            !shared
                .facets()
                .iter()
                .any(|(_, held)| held.has(&FacetId::new(facet)))
        );
        let kept = FacetId::new("later.version");
        assert!(shared.facets().get(&PAGE, &kept).is_some());
        assert!(graph.facets().get(&PAGE, &FacetId::new(facet)).is_some());
    }
}

#[test]
fn a_value_over_the_budget_is_refused_and_left_out() {
    let graph = page(&[("page.body", json!("x".repeat(MAX_VALUE_BYTES)))]);
    assert!(validate(&graph).unwrap_err().contains("too large"));
    validate(&shared_part(&graph).unwrap()).unwrap();
}

#[test]
fn records_must_have_their_shape_and_refer_to_their_own_content() {
    let session = json!({ "name": "Trip", "created_at_ms": 1, "changed_at_ms": 2 });
    let removed = json!({ "url": "https://a.test/", "changed_at_ms": 2 });
    let private = json!({
        "url": "https://a.test/", "changed_at_ms": 2, "facets": { "web.form_draft": "x" }
    });
    let bin = format!("{BIN}/{PAGE}");
    let kept = format!("{CLIP}/{}", "0a".repeat(32));
    with(SESSION, session.clone()).unwrap();
    with(&bin, removed.clone()).unwrap();
    with(&kept, clip(7)).unwrap();
    with("later/1", json!({ "any": "shape" })).unwrap();
    for (key, body) in [
        (SESSION, json!({ "name": "Trip" })),
        ("bin/not-a-page", removed),
        (&bin, session),
        (&bin, private),
        (&kept, clip(8)),
        (&kept, json!({ "changed_at_ms": 1, "parts": [] })),
        ("clip/short", clip(7)),
    ] {
        assert!(with(key, body.clone()).is_err(), "{key} {body}");
    }
}

#[test]
fn the_later_change_to_one_record_wins_in_either_order() {
    let named = |name: &str, at: u64| {
        let body = json!({ "name": name, "created_at_ms": 1, "changed_at_ms": at });
        Records([(SESSION.to_string(), body)].into())
    };
    let (shared, ours, theirs) = (named("Old", 1), named("Ours", 5), named("Theirs", 9));
    for (a, b) in [(&ours, &theirs), (&theirs, &ours)] {
        let merged = Browsing.merge(std::slice::from_ref(&shared), a, b).unwrap();
        assert_eq!(merged, theirs);
    }
}

#[test]
fn the_bin_is_shared_without_what_belongs_to_a_device_or_is_too_large() {
    let session = |at| records::Session {
        name: None,
        created_at_ms: 1,
        changed_at_ms: at,
        parent: None,
    };
    let removed = |facets| records::Removed {
        url: "https://a.test/".into(),
        title: None,
        tags: Vec::new(),
        changed_at_ms: 2,
        nested: None,
        facets: Some(facets),
    };
    let sent = |accepted: Option<&Graph>, bin: Option<beside::Bin>| {
        let beside = beside::Beside {
            bin,
            ..session(1).into()
        };
        let sent = outgoing(&page(&[]), accepted, beside).unwrap();
        validate(&sent).unwrap();
        sent
    };
    let facets = json!({ "web.cookies": "x", "big": "x".repeat(MAX_VALUE_BYTES), "note": 1 });
    let many: serde_json::Map<_, _> = (0..9)
        .map(|n| (format!("part{n}"), json!("x".repeat(MAX_VALUE_BYTES / 5))))
        .collect();
    let many = removed(Value::Object(many));
    let bin = beside::Bin::from([(PAGE, removed(facets)), (Uuid::from_u128(2), many)]);
    let first = sent(None, Some(bin));
    let held = beside::bin(&first).unwrap();
    assert_eq!(held[&PAGE].facets, Some(json!({ "note": 1 })));
    assert_eq!(held[&Uuid::from_u128(2)].facets, None);
    assert_eq!(beside::bin(&sent(Some(&first), None)).unwrap(), held);
    let emptied = sent(Some(&first), Some(beside::Bin::new()));
    assert!(beside::bin(&emptied).unwrap().is_empty());
    let without = beside::without_bin(&first).unwrap();
    assert!(beside::bin(&without).unwrap().is_empty());
    assert!(about(&without).unwrap().is_some());
}

fn titled(graph: &Graph, title: &str) -> Graph {
    let mut graph = graph.clone();
    let edit = CapturedDelta::ReplaySetNodeTitleById {
        node_id: PAGE.to_string(),
        title: title.into(),
    };
    replay_captured_deltas_onto(&mut graph, vec![edit]);
    graph
}

fn added(graph: &Graph, id: u128, named: &str, at: u64) -> Graph {
    let mut graph = graph.clone();
    let edit = CapturedDelta::ReplayAddNodeWithIdIfMissing {
        id: Uuid::from_u128(id).to_string(),
        url: format!("https://{id}.test/"),
        position: [0.0, 0.0],
    };
    replay_captured_deltas_onto(&mut graph, vec![edit]);
    let body = json!({ "name": named, "created_at_ms": 1, "changed_at_ms": at });
    let records = Records([(SESSION.to_string(), body)].into());
    VOCABULARY.write(&mut graph, &records).unwrap();
    graph
}

fn title(graph: &Graph) -> String {
    let (_, page) = graph.nodes().find(|(_, node)| node.id == PAGE).unwrap();
    page.title.to_string()
}

#[test]
fn pages_and_the_name_from_two_devices_meet_in_either_order() {
    let base = added(&page(&[]), 2, "Old", 1);
    let ours = added(&base, 3, "Ours", 5);
    let theirs = added(&base, 4, "Theirs", 9);
    for (ours, theirs) in [(&ours, &theirs), (&theirs, &ours)] {
        let met = settle(Some(&base), ours, std::slice::from_ref(theirs), &[], None).unwrap();
        assert!(met.asks.is_empty());
        assert_eq!(met.graph.nodes().count(), 4);
        let records = VOCABULARY.read(&met.graph).unwrap();
        assert_eq!(records.0[SESSION]["name"], "Theirs");
    }
    let met = settle(
        Some(&base),
        &base,
        &[ours, theirs],
        std::slice::from_ref(&base),
        None,
    );
    assert_eq!(met.unwrap().graph.nodes().count(), 4);
}

#[test]
fn two_titles_for_one_page_are_asked_about_and_the_choice_is_kept() {
    let base = titled(&page(&[]), "Base");
    let (ours, theirs) = (titled(&base, "Ours"), [titled(&base, "Theirs")]);
    let met = |choice| settle(Some(&base), &ours, &theirs, &[], choice).unwrap();
    assert_eq!(met(None).asks.len(), 1);
    for (side, wanted) in [(Side::Ours, "Ours"), (Side::Theirs, "Theirs")] {
        let met = met(Some(side));
        assert!(met.asks.is_empty());
        assert_eq!(title(&met.graph), wanted);
    }
}

#[test]
fn sources_saved_on_two_devices_are_all_kept_in_one_order() {
    let naming = |names: &[&str]| page(&[(SAVED_SOURCES, json!(names))]);
    let named = |graph: &Graph| {
        let held = graph.facets().get(&PAGE, &FacetId::new(SAVED_SOURCES));
        held.cloned().unwrap()
    };
    let base = naming(&["m"]);
    let (ours, theirs) = (naming(&["m", "z", "a", "a"]), naming(&["m", "k", "a"]));
    for choice in [None, Some(Side::Ours), Some(Side::Theirs)] {
        for (ours, theirs) in [(&ours, &theirs), (&theirs, &ours)] {
            let heads = std::slice::from_ref(theirs);
            let met = settle(Some(&base), ours, heads, &[], choice).unwrap();
            assert!(met.asks.is_empty());
            assert_eq!(named(&met.graph), json!(["m", "a", "a", "k", "z"]));
        }
    }
    let heads = std::slice::from_ref(&base);
    let alone = settle(Some(&base), &ours, heads, &[], None).unwrap();
    assert_eq!(named(&alone.graph), named(&ours));
}
