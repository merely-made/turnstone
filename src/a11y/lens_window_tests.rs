// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::panes::{FrisketId, FrisketLayout, GraphId, PaneId, PaneKindId, PaneNode};

#[test]
fn lens_projection_identity_keeps_retained_links_per_window_and_refuses_missing_lenses() {
    let mut app = App::test_stub();
    app.lenses.clear();
    for ordinal in 0..2 {
        let pane = PaneId(40 + ordinal as u64);
        app.lenses.push(Some(FrisketLayout {
            id: FrisketId::new(format!("lens-test-{ordinal}")),
            label: format!("Document {ordinal}"),
            root: PaneNode::Workspace(Box::new(
                crate::panes::workspace_bridge::OuterWorkspace::single(
                    pane.0,
                    format!("Document {ordinal}"),
                    (
                        PaneContent::Registered(PaneKindId::new("retained-test")),
                        GraphId::nil(),
                    ),
                ),
            )),
        }));
    }
    let mut roots = Vec::new();
    for ordinal in 0..2 {
        let pane = PaneId(40 + ordinal as u64);
        let mut document = Node::new(Role::Group);
        document.set_label("retained document");
        let links = ["First Gemini", "Second Gemini"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let mut link = Node::new(Role::Link);
                link.set_label(name);
                stitch(
                    &format!("test/lens/{ordinal}/link/{index}"),
                    link,
                    Vec::new(),
                )
            })
            .collect();
        let contribution = stitch(&format!("test/lens/{ordinal}/document"), document, links);
        let retained_ids: Vec<_> = contribution.nodes.iter().map(|(id, _)| *id).collect();
        let (tree, routes) = project_lens_with_contributions(
            &app,
            ordinal,
            std::collections::HashMap::from([(pane, contribution)]),
        )
        .expect("a live shared Workspace lens projects its retained subtree");
        let window = tree.nodes.iter().find(|(id, _)| *id == tree.root).unwrap();
        assert_eq!(window.1.role(), Role::Window);
        let close = node_id_for_path(&format!("turnstone/window/{}/close", ordinal + 1));
        if cfg!(target_os = "macos") {
            assert!(!routes.contains_key(&close));
        } else {
            assert!(window.1.children().contains(&close));
            assert_eq!(
                routes[&close].provenance,
                A11yRoute::WindowCaption(cambium_rootstock::WindowCommand::Close)
            );
        }
        let expected = app.native_window_title(ordinal + 1);
        assert!(expected.contains(&format!("Lens {}", ordinal + 1)));
        assert_eq!(window.1.label(), Some(expected.as_str()));
        assert!(
            retained_ids
                .iter()
                .all(|id| tree.nodes.iter().any(|(node, _)| node == id))
        );
        let mut forest = cambium_winit_a11y::guest::ForeignA11y::<uuid::Uuid>::new();
        forest
            .frame(tree.to_tree_update(None), &[])
            .expect("actual composed host publication");
        assert!(
            matches_lines(
                &crate::a11y::forest_lines(forest.published_forest()),
                &format!("window: {expected} >> link: First Gemini >> link: Second Gemini",)
            ),
            "window identity and retained link order remain in the published forest"
        );
        roots.push(tree.root);
    }
    assert_ne!(
        roots[0], roots[1],
        "distinct native lenses retain distinct roots"
    );
    assert!(project_lens_with_contributions(&app, 2, Default::default()).is_none());
    app.lenses[1] = None;
    assert!(project_lens_with_contributions(&app, 1, Default::default()).is_none());
}
