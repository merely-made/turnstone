use super::*;
use crate::action::{Action, Update};
use crate::content::{CapabilityStatus, ContentFacts, DocumentCapabilityFacts, StructureFacts};

const WELD_PAGE_ZOOM_DETAIL: &str = "the requested scale is applied as a CEF zoom level, but Windows runs CEF's UI thread separately so the effective level cannot be read back";

#[test]
fn only_a_person_with_the_ui_id_renders_as_you() {
    use mere::model::author::Author;
    let app = App::test_stub();
    assert_eq!(journal_author_label(&app, &Author::user()), "you");
    for author in [
        Author::script("user", "body-1").via("turnstone"),
        Author::engine("user", "host-1").via("turnstone"),
        Author::rule("user", "rule-1").via("turnstone"),
    ] {
        assert_eq!(journal_author_label(&app, &author), author.to_string());
        assert_ne!(journal_author_label(&app, &author), "you");
    }
}

#[test]
fn no_focus_reports_none_honestly() {
    let app = App::test_stub();
    let sections = inspector_sections(&app);
    assert_eq!(
        sections[0].rows,
        vec![("Focused node".to_string(), "none".to_string())]
    );
    assert_eq!(
        sections[1].rows,
        vec![("Content state".to_string(), "none".to_string())]
    );
}

#[test]
fn content_tags_are_sorted_and_follow_tag_removal() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/tagged".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    assert!(app.graph_runtimes.tag_node(member, "zebra"));
    assert!(app.graph_runtimes.tag_node(member, "apple"));
    assert!(
        inspector_lines(&app)
            .iter()
            .any(|line| line == "Tags: apple, zebra")
    );
    assert!(app.graph_runtimes.untag_node(member, "apple"));
    assert!(
        inspector_lines(&app)
            .iter()
            .any(|line| line == "Tags: zebra")
    );
    assert!(app.graph_runtimes.untag_node(member, "zebra"));
    assert!(
        inspector_lines(&app)
            .iter()
            .any(|line| line == "Tags: none")
    );
}

#[test]
fn focused_node_with_live_content_reports_both_sections() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/page".to_string()));
    let node = app
        .graph_runtimes
        .focused_member()
        .expect("opened node focused");
    app.apply_update(Update::ContentSpawned {
        node,
        facts: Some(ContentFacts {
            engine: "genet.web".to_string(),
            lane: crate::content::ContentLane::Document,
            lineage: None,
            capabilities: Default::default(),
            structure: Some(StructureFacts {
                title: Some("The Page".to_string()),
                headings: 2,
                links: 5,
                outline: vec![
                    crate::content::OutlineFact {
                        depth: 0,
                        role: "group",
                        name: String::new(),
                    };
                    9
                ],
            }),
        }),
    });
    let lines = inspector_lines(&app);
    let has = |s: &str| lines.iter().any(|l| l.contains(s));
    assert!(has("URL: https://example.com/page"), "{lines:?}");
    assert!(has(&format!("Node id: {node}")));
    assert!(has("Map position pinned: no"));
    assert!(has("Content state: live"));
    assert!(has("Engine: genet.web"));
    assert!(has("Document title: The Page"));
    assert!(has("Document structure: headings=2 outline=9"));
    assert!(has("Outgoing links: 5"));
}

#[test]
fn a_lane_without_introspection_is_reported_not_synthesized() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/x".to_string()));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.apply_update(Update::ContentSpawned {
        node,
        facts: Some(ContentFacts {
            engine: "some.lane".to_string(),
            lane: crate::content::ContentLane::Document,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    });
    let lines = inspector_lines(&app);
    assert!(
        lines
            .iter()
            .any(|l| l == "Structural read: none for this lane")
    );
    assert!(!lines.iter().any(|l| l.starts_with("Document structure")));
}

#[test]
fn livery_and_weld_capability_limits_are_presented_honestly() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress(
        "https://example.com/capabilities".to_string(),
    ));
    let node = app.graph_runtimes.focused_member().unwrap();
    let livery = DocumentCapabilityFacts {
        find_in_page: CapabilityStatus::Supported,
        page_zoom: CapabilityStatus::Supported,
        page_capture: CapabilityStatus::Unsupported {
            reason: "Livery sessions do not capture rendered pages".into(),
        },
        navigation: CapabilityStatus::Partial {
            detail: "the host owns document lineage, policy, and refetch".into(),
        },
        request_filter: CapabilityStatus::Supported,
    };
    app.content.note_live(
        node,
        Some(ContentFacts {
            engine: "genet.livery".into(),
            lane: crate::content::ContentLane::Document,
            structure: None,
            lineage: None,
            capabilities: livery,
        }),
    );
    let lines = inspector_lines(&app);
    assert!(lines.iter().any(|line| line == "Find in page: supported"));
    assert!(lines.iter().any(|line| line == "Request filter: supported"));
    assert!(lines.iter().any(|line| line == "Page zoom: supported"));
    assert!(lines.iter().any(|line| {
        line == "Page capture: unavailable: Livery sessions do not capture rendered pages"
    }));
    assert!(lines.iter().any(|line| {
        line == "Navigation controls: partial: the host owns document lineage, policy, and refetch"
    }));
    assert!(lines.iter().any(|line| line == "Requested page zoom: 100%"));
    app.content.note_page_zoom(
        node,
        crate::content::PageZoomFacts {
            requested: 1.25,
            applied: 1.25,
            min: 0.25,
            max: 5.0,
        },
    );
    assert!(
        inspector_lines(&app)
            .iter()
            .any(|line| line == "Requested page zoom: 100% (applied 125%)")
    );
    app.content.note_closed(node);

    app.content.note_live(
        node,
        Some(ContentFacts {
            engine: "weld.chromium".into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: DocumentCapabilityFacts {
                find_in_page: CapabilityStatus::Supported,
                page_zoom: CapabilityStatus::Partial {
                    detail: WELD_PAGE_ZOOM_DETAIL.into(),
                },
                page_capture: CapabilityStatus::Unsupported {
                    reason: "Turnstone has not projected Weld snapshots yet".into(),
                },
                navigation: CapabilityStatus::Supported,
                request_filter: CapabilityStatus::Partial {
                    detail: "web sockets are not asked about".into(),
                },
            },
        }),
    );
    let lines = inspector_lines(&app);
    assert!(
        lines
            .iter()
            .any(|line| line == "Navigation controls: supported")
    );
    assert!(
        lines
            .iter()
            .any(|line| *line == format!("Page zoom: partial: {WELD_PAGE_ZOOM_DETAIL}"))
    );
    assert!(lines.iter().any(|line| {
        line == "Page capture: unavailable: Turnstone has not projected Weld snapshots yet"
    }));
    assert!(
        lines
            .iter()
            .any(|line| line == "Request filter: partial: web sockets are not asked about")
    );

    assert!(lines.iter().any(|line| line == "Requested page zoom: 100%"));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::PageZoomIn { member: node });
    assert!(
        inspector_lines(&app)
            .iter()
            .any(|line| line == "Requested page zoom: 110%")
    );
}

#[test]
fn closing_content_drops_the_facts() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/x".to_string()));
    let node = app.graph_runtimes.focused_member().unwrap();
    app.apply_update(Update::ContentSpawned {
        node,
        facts: Some(ContentFacts {
            engine: "genet.web".to_string(),
            lane: crate::content::ContentLane::Document,
            structure: None,
            lineage: None,
            capabilities: Default::default(),
        }),
    });
    assert!(app.content.facts(node).is_some());
    app.update(Action::ToggleNodeContent);
    assert!(app.content.facts(node).is_none());
    let lines = inspector_lines(&app);
    assert!(lines.iter().any(|l| l == "Content state: none"));
    assert!(!lines.iter().any(|l| l.starts_with("Engine")));
}

#[test]
fn inspector_reads_published_resident_graph_record_card() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://resident/notes".into()));
    let resident_pane = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            (content.kind_id().as_str() == crate::resident_graph::PANE_KIND).then_some(id)
        })
        .expect("resident graph pane should open");
    app.update(Action::SummonPane(crate::panes::PaneKindId::new(
        crate::panes::kind::INSPECTOR,
    )));
    let inspector_pane = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            matches!(content, crate::panes::PaneContent::Inspector).then_some(id)
        })
        .expect("inspector pane should open");
    app.active_pane = Some(resident_pane);
    let card = chirograph::PortableCardV1 {
        title: "Field Notes".into(),
        values: vec![chirograph::CardValueV1 {
            label: "Address".into(),
            value: "https://example.org/notes".into(),
        }],
        badges: Vec::new(),
        media: Vec::new(),
    };
    let record = crate::resident_graph::surface_record(
        crate::resident_graph::LABEL,
        "Resident graph: notes",
        &mere_view::ViewStatus::Ready,
        Some("urn:example:rec-1"),
        Some(&card),
    );
    assert!(app.publish_surface_record(resident_pane, Some(record)));
    let sections = inspector_sections_for_pane(&app, inspector_pane);
    assert!(sections.iter().any(|s| {
        s.title == "Resident graph"
            && s.rows.iter().any(|(k, v)| k == "Graph" && v == "Resident graph: notes")
            && s.rows.iter().any(|(k, v)| k == "Focused record" && v == "Field Notes")
    }));
    assert!(sections.iter().any(|s| {
        s.title == "Record"
            && s.rows.iter().any(|(k, v)| k == "Address" && v == "https://example.org/notes")
    }));
}

#[test]
fn relations_group_by_family_and_attached_fields_name_their_rule() {
    use kernel::graph::apply::{GraphDelta, add_node, apply_graph_delta, assert_relation};
    use kernel::graph::{
        Field, FieldDefinition, FieldExtent, FieldId, Graph, RelationClaim, ScalarField,
    };
    use mere::profile::core::ids;

    let mut graph = Graph::new();
    let member = uuid::Uuid::from_u128(1);
    let mut node =
        |id, url: &str| add_node(&mut graph, Some(id), url.to_owned(), Default::default());
    let from = node(member, "https://from.test/");
    let to = node(uuid::Uuid::from_u128(2), "https://to.test/");
    for predicate in [ids::REL_CITES, ids::REL_QUOTES] {
        assert_relation(&mut graph, from, to, RelationClaim::of(predicate)).unwrap();
    }
    apply_graph_delta(
        &mut graph,
        GraphDelta::AddField {
            field: Field::new(
                FieldId::from_uuid(uuid::Uuid::from_u128(9)),
                FieldDefinition::Scalar(ScalarField::Const(0.)),
            )
            .with_extent(FieldExtent::AttachedToNode(member)),
        },
    );

    let sections = graph_details::sections(&graph, from, member);
    assert_eq!(
        sections[0].rows,
        vec![
            ("Total".to_string(), "2".to_string()),
            ("Semantic".to_string(), "2: Cites, Quotes".to_string()),
        ]
    );
    assert_eq!(sections[1].title, "Attached fields");
    assert_eq!(sections[1].rows[0].1, "Scalar, active");

    let target = graph_details::sections(&graph, to, uuid::Uuid::from_u128(2));
    assert_eq!(target.len(), 1);
    assert_eq!(target[0].rows[0].1, "2");
}
