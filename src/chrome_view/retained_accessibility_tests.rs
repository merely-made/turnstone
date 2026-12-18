// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::Action;
use crate::app::App;

fn activate(chrome: &mut ChromeSurfaces, label: &str) -> Vec<ChromeIntent> {
    let controls = chrome.accessibility_controls(1024, 700);
    let matches: Vec<_> = controls
        .iter()
        .filter(|(_, n, _, _, _)| n.label() == Some(label))
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "{label}: {:?}",
        controls
            .iter()
            .filter_map(|(_, n, _, _, _)| n.label())
            .collect::<Vec<_>>()
    );
    let (_, node, source, generation, _) = matches[0];
    assert!(node.supports_action(accesskit::Action::Click));
    let action = if node.is_expanded() == Some(false) {
        accesskit::Action::Expand
    } else {
        accesskit::Action::Click
    };
    assert!(node.supports_action(action));
    let (source, generation) = (*source, *generation);
    assert!(
        chrome
            .accessibility_action(source, generation, accesskit::Action::Focus, 1024, 700)
            .is_some()
    );
    assert!(
        chrome
            .accessibility_controls(1024, 700)
            .iter()
            .any(|(_, _, current, _, focused)| *current == source && *focused)
    );
    chrome
        .accessibility_action(source, generation, action, 1024, 700)
        .expect("current control")
}

#[test]
fn retained_relationship_controls_use_exact_members_and_reject_retired_targets() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://fixture.test/frame".into()));
    let pane = app.default_graph_pane();
    let source = app.graph_pane_focused_member(pane).unwrap();
    let first = app
        .with_graph_pane(pane, |canvas| {
            canvas.open_member_as_new_node(None, "https://fixture.test/shared")
        })
        .unwrap();
    let second = app
        .with_graph_pane(pane, |canvas| {
            canvas.open_member_as_new_node(None, "https://fixture.test/shared")
        })
        .unwrap();
    app.graph_pane_select_member(pane, source);
    let mut chrome = ChromeSurfaces::new();
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    activate(&mut chrome, "Page connections");
    activate(&mut chrome, "Add relation");
    activate(&mut chrome, "Frame member");
    let stale = chrome
        .accessibility_controls(1024, 700)
        .into_iter()
        .find(|(_, node, _, _, _)| {
            node.label()
                .is_some_and(|label| label == format!("Relate to {first}"))
        })
        .unwrap();
    let intents = activate(&mut chrome, &format!("Relate to {second}"));
    for intent in intents {
        if let ChromeIntent::EditRelationship(edit) = intent {
            app.update(Action::EditRelationship(edit));
        }
    }
    assert!(
        chrome
            .accessibility_action(stale.2, stale.3, accesskit::Action::Click, 1024, 700)
            .is_none()
    );
    assert!(
        chrome
            .accessibility_action(stale.2, stale.3, accesskit::Action::Focus, 1024, 700)
            .is_none()
    );
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    activate(&mut chrome, "Add relation");
    activate(&mut chrome, "Frame member");
    let intents = activate(&mut chrome, &format!("Relate to {first}"));
    for intent in intents {
        if let ChromeIntent::EditRelationship(edit) = intent {
            app.update(Action::EditRelationship(edit));
        }
    }
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    activate(&mut chrome, "Edit assertions");
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    let edit = chrome
        .accessibility_controls(1024, 700)
        .into_iter()
        .filter_map(|(_, node, _, _, _)| {
            node.label()
                .filter(|label| {
                    label.starts_with("Edit assertion ") && label.ends_with(&first.to_string())
                })
                .map(str::to_owned)
        })
        .next()
        .unwrap_or_else(|| {
            panic!(
                "existing assertion picker; controls: {:?}",
                chrome
                    .accessibility_controls(1024, 700)
                    .iter()
                    .filter_map(|(_, n, _, _, _)| n.label())
                    .collect::<Vec<_>>()
            )
        });
    activate(&mut chrome, &edit);
    for intent in activate(&mut chrome, "Remove assertion") {
        if let ChromeIntent::EditRelationship(edit) = intent {
            app.update(Action::EditRelationship(edit));
        }
    }
    let graph = app.graph_runtimes.graph();
    assert!(
        !graph
            .arrangement_edges()
            .any(|edge| edge.from == graph.get_node_by_id(source).unwrap().0
                && edge.to == graph.get_node_by_id(first).unwrap().0)
    );
    chrome.sync(&app, &[(0, 1024.0, 700.0)]);
    activate(&mut chrome, "Add relation");
    activate(&mut chrome, "Frame member");
    for intent in activate(&mut chrome, &format!("Relate to {first}")) {
        if let ChromeIntent::EditRelationship(edit) = intent {
            app.update(Action::EditRelationship(edit));
        }
    }
    let graph = app.graph_runtimes.graph();
    for member in [first, second] {
        assert!(
            graph
                .arrangement_edges()
                .any(|edge| edge.from == graph.get_node_by_id(source).unwrap().0
                    && edge.to == graph.get_node_by_id(member).unwrap().0)
        );
    }
}

#[test]
fn connection_report_exposes_its_contents_to_accessibility_controls() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/path?secret".into()));
    let mut chrome = ChromeSurfaces::new();
    let sizes = [(0, 1024.0, 700.0)];
    chrome.sync(&app, &sizes);
    activate(&mut chrome, "Connection report");
    chrome.sync(&app, &sizes);
    let controls = chrome.accessibility_controls(1024, 700);
    let (_, close, _, _, _) = controls.iter()
        .find(|(_, node, _, _, _)| node.label() == Some("Close connection report"))
        .expect("report can be dismissed");
    let summary = close.description().expect("report details");
    assert!(summary.contains("https://example.test"));
    assert!(!summary.contains("secret"));
    activate(&mut chrome, "Close connection report");
    assert!(!chrome.has_menu());
}
