// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn followed_rename_empty_title_is_sized_focusable_and_submits_text() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://resident/notes".into()));
    let source = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            (content.kind_id().as_str() == crate::resident_graph::PANE_KIND).then_some(id)
        })
        .expect("resident surface pane");
    app.update(Action::SummonPane(crate::panes::PaneKindId::new(
        crate::panes::kind::INSPECTOR,
    )));
    let inspector = app
        .frisket
        .iter_leaves()
        .find_map(|(id, content, _)| {
            matches!(content, crate::panes::PaneContent::Inspector).then_some(id)
        })
        .expect("Inspector pane");
    app.active_pane = Some(source);
    assert!(app.publish_surface_record(
        source,
        Some(cambium::SurfaceRecord {
            id: Some("record-a".into()),
            title: "Record A".into(),
            sections: Vec::new(),
        }),
    ));
    assert!(app.publish_surface_actions(
        source,
        Some(cambium::SurfaceActions {
            target: "owner-session-revision".into(),
            status: String::new(),
            offers: vec![cambium::SurfaceActionOffer {
                id: "rename".into(),
                label: "Rename".into(),
                explanation: "Rename this record.".into(),
                submit_label: "Rename".into(),
                fields: vec![cambium::SurfaceActionField {
                    name: "title".into(),
                    label: "Title".into(),
                    description: String::new(),
                    required: false,
                    input: cambium::SurfaceActionInput::Text { max_bytes: 4096 },
                }],
            }],
        }),
    ));
    let (followed_source, admission, _) = app.followed_actions(inspector).expect("followed offer");
    assert_eq!(followed_source, source);

    let mut pane = InspectorPane::new();
    pane.sync(&app, inspector, 480.0, 720.0, None, None, "unconfigured");
    pane.scene(480, 720, 1.0);
    let offer = taproot::Selector::role("button")
        .with_attr("data-inspector-action-offer", "rename")
        .on_surface("inspector");
    let point = pane
        .selector_point(&offer)
        .unwrap()
        .expect("Rename offer visible");
    assert!(pane.click(point.0, point.1, 480, 720).is_empty());

    pane.scene(480, 720, 1.0);
    let title = taproot::Selector::role("textbox")
        .with_attr("aria-label", "Title")
        .on_surface("inspector");
    let (node, rect) = {
        let dom = pane.dom.borrow();
        let nodes = pane.layout.matching_nodes(&dom, &title);
        assert_eq!(nodes.len(), 1, "exactly one Title input");
        let node = nodes[0];
        let rect = pane
            .layout
            .painted_rect(&dom, node)
            .expect("Title laid out");
        (node, rect)
    };
    assert!(
        rect.2 > 0.0 && rect.3 >= 20.0,
        "empty Title must have usable size: {rect:?}"
    );
    let point = pane
        .selector_point(&title)
        .unwrap()
        .expect("Title is visible and clickable");
    assert!(pane.click(point.0, point.1, 480, 720).is_empty());
    assert_eq!(
        pane.runner.focus(),
        Some(node),
        "click focuses the empty Title input"
    );
    pane.key_inline(cambium::KeyEvent::new(cambium::Key::Character(
        "New title".into(),
    )));
    assert_eq!(pane.runner.state().action_inputs[0].text(), "New title");

    pane.scene(480, 720, 1.0);
    let submit = taproot::Selector::role("button")
        .with_attr("data-inspector-action-submit", "rename")
        .on_surface("inspector");
    let point = pane
        .selector_point(&submit)
        .unwrap()
        .expect("Rename submit visible");
    assert_eq!(
        pane.click(point.0, point.1, 480, 720),
        vec![InspectorIntent::RecordAction {
            source,
            admission,
            submission: cambium::SurfaceActionSubmission {
                target: "owner-session-revision".into(),
                action: "rename".into(),
                values: vec![("title".into(), "New title".into())],
            },
        }],
    );
}
