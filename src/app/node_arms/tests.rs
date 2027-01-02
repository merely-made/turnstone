use crate::action::{Action, Effect};
use crate::app::App;

#[test]
fn stale_link_source_refuses_without_recording_an_address_open() {
    let mut app = App::test_stub();
    let count = app.graph_runtimes.graph().node_count();
    app.take_events();
    app.update(Action::FollowContentLink {
        source: uuid::Uuid::new_v4(),
        url: "https://trail.test/refused".into(),
        new_surface: true,
        asker: Default::default(),
    });
    assert_eq!(app.graph_runtimes.graph().node_count(), count);
    assert!(!app.take_events().iter().any(|event| matches!(event, crate::observe::AppEvent::AddressOpened(url) if url == "https://trail.test/refused")));
}

#[test]
fn content_link_navigates_its_own_graph_and_fetches_its_new_member() {
    use crate::panes::{GraphId, PaneContent, PaneId, PaneNode, SplitAxis};
    use crate::surface::{FocusTarget, SurfaceId};
    let mut app = App::test_stub();
    let graph_a = app.graph_runtimes.active_graph();
    let canvas_a = app.graph_runtimes.canvas_mut(graph_a).unwrap();
    canvas_a.visit("https://other.test/a");
    canvas_a.visit("https://other.test/b");
    let graph_b = GraphId::new();
    let mut canvas_b = cartography::canvas::Canvas::new();
    let source_key = canvas_b.visit("https://source.test/");
    let source = canvas_b.graph().get_node(source_key).unwrap().id;
    let canvas_a = app.graph_runtimes.canvas_mut(graph_a).unwrap();
    canvas_a.recover_node(source, "https://other.test/duplicate", None, &[]);
    let untouched = serde_json::to_value(canvas_a.graph().to_snapshot_at(0)).unwrap();
    app.graph_runtimes
        .activate_or_insert(graph_b, None, canvas_b);
    assert!(app.graph_runtimes.activate(graph_a));
    let pane_a = PaneId(0);
    let pane_b = PaneId(1);
    app.frisket.root = PaneNode::Split {
        axis: SplitAxis::Horizontal,
        ratio: 0.5,
        first: Box::new(PaneNode::Leaf {
            pane_id: pane_a,
            content: PaneContent::Orrery,
            graph_id: graph_a,
        }),
        second: Box::new(PaneNode::Leaf {
            pane_id: pane_b,
            content: PaneContent::Orrery,
            graph_id: graph_b,
        }),
    };
    app.next_pane_id = 2;
    app.index_pane_spaces();
    app.active_pane = None;
    app.focus = FocusTarget::Chrome;
    let ambiguous = app.update(Action::FollowContentLink {
        source,
        url: "https://ambiguous.test/".into(),
        new_surface: true,
        asker: Default::default(),
    });
    assert!(!ambiguous.iter().any(|effect| matches!(effect, Effect::FetchPage { .. })));
    assert!(app.graph_runtimes.canvas(graph_a).unwrap().graph().get_node_by_url("https://ambiguous.test/").is_none());
    assert!(app.graph_runtimes.canvas(graph_b).unwrap().graph().get_node_by_url("https://ambiguous.test/").is_none());
    app.active_pane = Some(pane_b);
    app.focus = FocusTarget::Content {
        node: source,
        appearance: SurfaceId::content(source),
    };
    let effects = app.update(Action::FollowContentLink {
        source,
        url: "https://target.test/".into(),
        new_surface: true,
        asker: Default::default(),
    });
    let target = app
        .graph_runtimes
        .canvas(graph_b)
        .unwrap()
        .graph()
        .nodes()
        .find(|(_, node)| node.url() == "https://target.test/")
        .unwrap()
        .1
        .id;
    assert!(effects.iter().any(|effect| matches!(effect,
        Effect::FetchPage { node, url, .. } if *node == target && url == "https://target.test/")));
    assert_eq!(
        serde_json::to_value(
            app.graph_runtimes
                .canvas(graph_a)
                .unwrap()
                .graph()
                .to_snapshot_at(0)
        )
        .unwrap(),
        untouched
    );
    let graph = app.graph_runtimes.canvas(graph_b).unwrap().graph();
    assert!(
        graph
            .surface_relation_buckets()
            .any(
                |(_, from, to, payload)| graph.get_node(from).unwrap().id == source
                    && graph.get_node(to).unwrap().id == target
                    && payload
                        .traversal
                        .iter()
                        .flat_map(|data| &data.traversals)
                        .any(|event| event.trigger == kernel::graph::NavigationTrigger::LinkClick)
            )
    );
}

#[test]
fn modified_link_opens_distinct_surfaces_and_preserves_source() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://trail.test/source".into()));
    let source = app.graph_runtimes.focused_member().unwrap();
    for new_surface in [false, true, false] {
        app.update(Action::FollowContentLink {
            source,
            url: "https://trail.test/shared".into(),
            new_surface,
            asker: Default::default(),
        });
    }
    let graph = app.graph_runtimes.graph();
    let targets: Vec<_> = graph
        .nodes()
        .filter(|(_, node)| node.url() == "https://trail.test/shared")
        .map(|(_, node)| node.id)
        .collect();
    assert_eq!(targets.len(), 2);
    assert_ne!(targets[0], targets[1]);
    let clicks: Vec<_> = graph
        .surface_relation_buckets()
        .flat_map(|(_, from, to, data)| {
            data.traversal.iter().flat_map(move |events| {
                events.traversals.iter().map(move |event| (from, to, event))
            })
        })
        .collect();
    assert_eq!(clicks.len(), 3);
    for (from, to, event) in clicks {
        assert_eq!(graph.get_node(from).unwrap().id, source);
        assert!(targets.contains(&graph.get_node(to).unwrap().id));
        assert_eq!(event.trigger, kernel::graph::NavigationTrigger::LinkClick);
        assert!(event.timestamp_ms > 0);
    }
    let count = graph.node_count();
    app.update(Action::OpenAddress("https://trail.test/shared".into()));
    assert_eq!(app.graph_runtimes.graph().node_count(), count);
    app.update(Action::OpenAddress("https://trail.test/typed".into()));
    let snapshot = app.graph_runtimes.graph().to_snapshot_at(0);
    let navigation = snapshot.navigation.snapshot();
    assert!(navigation.visits.iter().any(|visit| {
        navigation.entries[visit.entry].payload == "https://trail.test/typed"
            && visit.inbound.as_ref().is_some_and(|event| {
                event.kind == kernel::graph::NodeHistoryTransitionKind::UrlTyped
            })
    }));
    assert_eq!(
        app.graph_runtimes
            .graph()
            .surface_relation_buckets()
            .flat_map(|(_, _, _, payload)| payload
                .traversal
                .iter()
                .flat_map(|data| &data.traversals))
            .count(),
        3
    );
}

#[test]
fn opening_an_address_keeps_the_new_selection_through_pane_rendering() {
    let mut app = App::test_stub();
    let pane = app.default_graph_pane();

    app.update(Action::OpenAddress("https://example.com/".into()));
    let selected = app
        .graph_runtimes
        .focused_member()
        .expect("opening an address selects its node");

    app.graph_pane_frame(pane, 800, 600)
        .expect("the default pane owns the active graph");
    assert_eq!(app.graph_pane_focused_member(pane), Some(selected));
    assert_eq!(app.graph_runtimes.focused_member(), Some(selected));
}

#[test]
fn committed_content_navigation_grows_the_same_members_lineage() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    let before = app.graph_runtimes.graph().node_count();

    let effects = app.update(Action::ContentNavigationCommitted {
        member,
        url: "https://www.iana.org/help/example-domains".into(),
    });

    assert_eq!(app.graph_runtimes.graph().node_count(), before);
    assert_eq!(
        app.graph_runtimes
            .graph()
            .get_node_by_id(member)
            .map(|(_, node)| node.url()),
        Some("https://www.iana.org/help/example-domains")
    );
    let key = app.graph_runtimes.graph().get_node_by_id(member).unwrap().0;
    assert_eq!(
        app.graph_runtimes
            .graph()
            .node_history_projection(key)
            .entries,
        vec![
            "https://example.com/".to_string(),
            "https://www.iana.org/help/example-domains".to_string(),
        ]
    );
    assert!(effects.contains(&Effect::SaveSession));
}

#[test]
fn a_web_view_loads_a_typed_page_once() {
    let mut app = App::test_stub();
    let url = "https://example.com/once";
    let opened = app.update(Action::OpenAddress(url.into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    let request = opened.iter().find_map(|effect| match effect {
        Effect::FetchPage { request, .. } => Some(*request),
        _ => None,
    });
    note_zoomable(&mut app, node);
    let effects = app.apply_update(crate::action::Update::PageFetched {
        request: request.unwrap(),
        node,
        url: url.into(),
        result: Ok(crate::action::FetchedPage::text(
            Some("text/html".into()),
            "<title>Once</title>",
        )),
    });
    assert!(!effects.iter().any(|effect| matches!(
        effect,
        Effect::SpawnContent { .. } | Effect::UpdateContent { .. } | Effect::CloseContent { .. }
    )));
    let graph = app.graph_runtimes.graph();
    assert_eq!(graph.get_node_by_id(node).unwrap().1.title, "Once");
}

fn note_zoomable(app: &mut App, member: uuid::Uuid) {
    app.content.note_live(
        member,
        Some(crate::content::ContentFacts {
            engine: "test.surface".into(),
            lane: crate::content::ContentLane::Surface,
            structure: None,
            lineage: None,
            capabilities: crate::content::DocumentCapabilityFacts {
                page_zoom: crate::content::CapabilityStatus::Partial {
                    detail: "applied, but the effective level is not read back".into(),
                },
                ..Default::default()
            },
        }),
    );
}

fn requested(app: &App, member: uuid::Uuid) -> Option<f32> {
    app.browser.get(member).and_then(|state| state.page_scale)
}

#[test]
fn page_zoom_steps_the_chromium_ladder_and_persists_the_request() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/zoom".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    note_zoomable(&mut app, member);

    let effects = app.update(Action::PageZoomIn { member });
    assert_eq!(requested(&app, member), Some(1.1));
    assert!(effects.contains(&Effect::SaveSession));
    assert!(effects.contains(&Effect::ScaleContent {
        node: member,
        scale: 1.1
    }));

    app.update(Action::PageZoomIn { member });
    assert_eq!(requested(&app, member), Some(1.25));

    app.update(Action::PageZoomOut { member });
    app.update(Action::PageZoomOut { member });
    app.update(Action::PageZoomOut { member });
    assert_eq!(requested(&app, member), Some(0.9), "1.25 → 1.1 → 1.0 → 0.9");

    let effects = app.update(Action::PageZoomReset { member });
    assert_eq!(requested(&app, member), None);
    assert!(effects.contains(&Effect::ScaleContent {
        node: member,
        scale: 1.0
    }));
    assert!(
        app.browser.is_empty(),
        "a reset node has nothing to persist"
    );
}

#[test]
fn the_ladder_ends_report_rather_than_stepping_past_themselves() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/zoom".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    note_zoomable(&mut app, member);
    app.browser.entry(member).page_scale = Some(5.0);

    let effects = app.update(Action::PageZoomIn { member });
    assert_eq!(effects, vec![Effect::Redraw]);
    assert_eq!(requested(&app, member), Some(5.0));
    assert!(app.take_events().iter().any(|event| matches!(
        event,
        crate::observe::AppEvent::AffordanceUnavailable { what, target }
            if *what == "page-zoom" && target.contains("largest scale")
    )));

    app.browser.entry(member).page_scale = Some(0.25);
    let effects = app.update(Action::PageZoomOut { member });
    assert_eq!(effects, vec![Effect::Redraw]);
    assert_eq!(requested(&app, member), Some(0.25));
}

#[test]
fn zoom_rows_appear_only_for_a_live_engine_that_reports_the_control() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.com/zoom".into()));
    let member = app.graph_runtimes.focused_member().unwrap();
    let labels = |app: &App| -> Vec<String> {
        app.available_actions()
            .into_iter()
            .map(|(label, _)| label)
            .collect()
    };

    assert!(!labels(&app).iter().any(|label| label == "Zoom in"));

    app.content.note_live(
        member,
        Some(crate::content::ContentFacts {
            engine: "test.opaque".into(),
            lane: crate::content::ContentLane::Document,
            structure: None,
            lineage: None,
            capabilities: crate::content::DocumentCapabilityFacts {
                page_zoom: crate::content::CapabilityStatus::Unsupported {
                    reason: "opaque surface has no document scale".into(),
                },
                ..Default::default()
            },
        }),
    );
    assert!(!labels(&app).iter().any(|label| label == "Zoom in"));
    let effects = app.update(Action::PageZoomIn { member });
    assert_eq!(effects, vec![Effect::Redraw]);
    assert_eq!(requested(&app, member), None);
    assert!(app.take_events().iter().any(|event| matches!(
        event,
        crate::observe::AppEvent::AffordanceUnavailable { what, target }
            if *what == "page-zoom"
                && target.contains("opaque surface has no document scale")
    )));

    note_zoomable(&mut app, member);
    let labels = labels(&app);
    for row in ["Zoom in", "Zoom out", "Reset zoom"] {
        assert!(labels.iter().any(|label| label == row), "{row} is offered");
    }
}

fn member_in_an_inactive_graph(url: &str) -> (App, uuid::Uuid) {
    let mut app = App::test_stub();
    let active = app.graph_runtimes.active_graph();
    let other = crate::panes::GraphId::new();
    let mut canvas = cartography::canvas::Canvas::new();
    let key = canvas.visit(url);
    let member = canvas.graph().get_node(key).unwrap().id;
    app.graph_runtimes.activate_or_insert(other, None, canvas);
    assert!(app.graph_runtimes.activate(active));
    assert!(app.graph_runtimes.graph().get_node_by_id(member).is_none());
    (app, member)
}

#[test]
fn choosing_a_viewer_respawns_a_member_of_an_inactive_graph() {
    let url = "https://other-graph.test/page";
    let (mut app, member) = member_in_an_inactive_graph(url);
    app.content.note_requested(member);

    let effects = app.update(Action::SetViewerOverride {
        member,
        viewer: Some("test.viewer".into()),
    });

    let at = |wanted: Effect| effects.iter().position(|effect| *effect == wanted);
    let carried = at(Effect::CarryPage { node: member }).expect("the page is read");
    let closed = at(Effect::CloseContent { node: member }).expect("the old engine closes");
    let opened = at(Effect::SpawnContent {
        node: member,
        url: url.into(),
    });
    assert!(carried < closed && closed < opened.expect("the new engine opens"));
}

#[test]
fn a_relative_submission_target_resolves_against_a_source_in_an_inactive_graph() {
    let (mut app, member) = member_in_an_inactive_graph("titan://capsule.test/dir/page");

    app.begin_smolweb_submission(Some(member), "upload".into());

    assert!(matches!(
        &app.omnibar.mode,
        crate::ui::OmnibarMode::SmolwebSubmission(prompt)
            if prompt.target == "titan://capsule.test/dir/upload"
    ));
}

#[test]
fn a_same_node_micron_target_resolves_against_a_source_in_an_inactive_graph() {
    let (mut app, member) =
        member_in_an_inactive_graph("7fc8950ec4e50695be76eddc8e539ee8:/page/index.mu");

    assert_eq!(
        app.resolve_micron_form_target(member, ":/page/submit.mu")
            .as_deref(),
        Some("7fc8950ec4e50695be76eddc8e539ee8:/page/submit.mu")
    );
}

#[test]
fn a_micron_form_opens_sends_and_answers_for_a_page_in_an_inactive_graph() {
    let address = "7fc8950ec4e50695be76eddc8e539ee8:/page/index.mu";
    let source = "`[Submit`:/page/capture.mu`fixed=ready]\n";
    let (mut app, member) = member_in_an_inactive_graph(address);
    app.content.note_fetched(
        member,
        address.into(),
        crate::content::FetchedDocument {
            bytes: source.as_bytes().to_vec(),
            content_type: None,
            body: source.into(),
            effective_url: Some(address.into()),
            http_response: None,
            acquired_at_ms: 1,
        },
        source.len(),
    );
    app.focus = crate::surface::FocusTarget::Content {
        node: member,
        appearance: crate::surface::SurfaceId::content(member),
    };
    assert!(
        app.available_actions()
            .iter()
            .any(|(_, action)| *action == Action::ComposeFocusedMicronForm)
    );

    app.update(Action::ComposeFocusedMicronForm);
    app.update(Action::OmnibarInsert("send".into()));
    let (request, target) = app
        .update(Action::OmnibarCommit)
        .into_iter()
        .find_map(|effect| match effect {
            Effect::SubmitMicron {
                request,
                source,
                submission,
            } if source == Some(member) => Some((request, submission.target)),
            _ => None,
        })
        .expect("the form is sent");
    assert_eq!(target, "7fc8950ec4e50695be76eddc8e539ee8:/page/capture.mu");

    app.apply_update(crate::action::Update::SmolwebSubmitted {
        request,
        source: Some(member),
        target,
        result: Err("the node refused it".into()),
    });
    assert!(matches!(
        &app.omnibar.mode,
        crate::ui::OmnibarMode::SmolwebSubmissionResult(result)
            if result.message == "failed: the node refused it"
    ));
}
