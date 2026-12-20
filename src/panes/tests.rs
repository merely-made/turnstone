use accesskit::{Node, Role};
use uxtree::{UxTree, node_id_for_path};

use crate::panes::*;

fn fixture_three_pane_frame() -> FrisketLayout {
    let g = GraphId::from_uuid(uuid::Uuid::from_u128(0xc01));
    FrisketLayout {
        id: FrisketId::new("reading"),
        label: "Reading".to_string(),
        root: PaneNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.6,
            first: Box::new(PaneNode::Leaf {
                pane_id: PaneId(1),
                content: PaneContent::Workbench,
                graph_id: g,
            }),
            second: Box::new(PaneNode::Split {
                axis: SplitAxis::Vertical,
                ratio: 0.5,
                first: Box::new(PaneNode::Leaf {
                    pane_id: PaneId(2),
                    content: PaneContent::Orrery,
                    graph_id: g,
                }),
                second: Box::new(PaneNode::Leaf {
                    pane_id: PaneId(3),
                    content: PaneContent::Registered(PaneKindId::new(kind::SETTINGS)),
                    graph_id: g,
                }),
            }),
        },
    }
}

#[test]
fn root_carries_frame_label() {
    let layout = fixture_three_pane_frame();
    let tree = project_frisket(&layout);
    let (_, root) = tree.nodes.iter().find(|(id, _)| *id == tree.root).unwrap();
    assert_eq!(root.role(), Role::Group);
    assert_eq!(root.label(), Some("Reading"));
}

#[test]
fn each_leaf_emits_a_pane_node_with_its_visible_label() {
    let layout = fixture_three_pane_frame();
    let tree = project_frisket(&layout);
    let labels: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|(_, n)| n.label().map(|s| s.to_string()))
        .collect();
    assert!(labels.contains(&"Read".to_string()));
    assert!(labels.contains(&"Map".to_string()));
    assert!(labels.contains(&"Settings".to_string()));
    assert!(!labels.contains(&kind::SETTINGS.to_string()));

    let arrange = PaneContent::Registered(PaneKindId::new(kind::ARRANGE));
    assert_eq!(arrange.label(), "Arrange");
    assert_eq!(arrange.tag(), kind::ARRANGE);
}

#[test]
fn split_nodes_carry_axis_and_ratio_in_description() {
    let layout = fixture_three_pane_frame();
    let tree = project_frisket(&layout);
    let split_descriptions: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|(_, n)| n.description().map(|s| s.to_string()))
        .collect();
    assert!(
        split_descriptions
            .iter()
            .any(|d| d.contains("Horizontal") && d.contains("0.60")),
        "expected horizontal split with ratio 0.60, got {split_descriptions:?}"
    );
    assert!(
        split_descriptions
            .iter()
            .any(|d| d.contains("Vertical") && d.contains("0.50"))
    );
}

#[test]
fn ids_are_deterministic_across_runs() {
    let layout = fixture_three_pane_frame();
    let a = project_frisket(&layout);
    let b = project_frisket(&layout);
    assert_eq!(a.root, b.root);
    let a_ids: Vec<_> = a.nodes.iter().map(|(id, _)| *id).collect();
    let b_ids: Vec<_> = b.nodes.iter().map(|(id, _)| *id).collect();
    assert_eq!(a_ids, b_ids);
}

#[test]
fn project_frame_with_attaches_subtree_to_matching_leaf() {
    let layout = fixture_three_pane_frame();

    let tree = project_frisket_with(&layout, |content, _| match content {
        PaneContent::Workbench => {
            let mut sub_root = Node::new(Role::Group);
            sub_root.set_label("workbench-content");
            Some(UxTree {
                root: node_id_for_path("workbench-content-fixture"),
                nodes: vec![(node_id_for_path("workbench-content-fixture"), sub_root)],
            })
        },
        _ => None,
    });

    assert!(
        tree.nodes
            .iter()
            .any(|(_, n)| n.label() == Some("workbench-content")),
        "expected attached workbench subtree to merge into the frisket"
    );
}

#[test]
fn set_split_ratio_clamps_and_finds_path() {
    let mut layout = fixture_three_pane_frame();
    assert_eq!(layout.split_at(&[]), Some((SplitAxis::Horizontal, 0.6)));
    assert!(layout.set_split_ratio(&[], 0.3));
    assert_eq!(layout.split_at(&[]), Some((SplitAxis::Horizontal, 0.3)));

    assert_eq!(
        layout.split_at(&[SplitChoice::Second]),
        Some((SplitAxis::Vertical, 0.5))
    );
    assert!(layout.set_split_ratio(&[SplitChoice::Second], 0.75));
    assert_eq!(
        layout.split_at(&[SplitChoice::Second]),
        Some((SplitAxis::Vertical, 0.75))
    );

    assert!(layout.set_split_ratio(&[], 5.0));
    assert_eq!(layout.split_at(&[]), Some((SplitAxis::Horizontal, 0.95)));
    assert!(layout.set_split_ratio(&[], -1.0));
    assert_eq!(layout.split_at(&[]), Some((SplitAxis::Horizontal, 0.05)));

    assert!(!layout.set_split_ratio(&[SplitChoice::First], 0.5));
    assert_eq!(layout.split_at(&[SplitChoice::First]), None);
}

#[test]
fn frame_layout_round_trips_through_serde() {
    let layout = fixture_three_pane_frame();
    let json = serde_json::to_string(&layout).expect("serialize");
    let restored: FrisketLayout = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(layout, restored);
}

#[test]
fn reparent_leaf_moves_leaf_without_losing_pane_id() {
    let mut layout = fixture_three_pane_frame();
    let settings_path = vec![SplitChoice::Second, SplitChoice::Second];
    let workbench_path = vec![SplitChoice::First];
    assert!(layout.reparent_leaf(&settings_path, &workbench_path, InsertSide::Left));

    let settings_after = crate::panes::layout::path_for_pane_id(&layout.root, PaneId(3))
        .expect("settings still present");
    let workbench_after = crate::panes::layout::path_for_pane_id(&layout.root, PaneId(1))
        .expect("workbench still present");
    let orrery_after = crate::panes::layout::path_for_pane_id(&layout.root, PaneId(2))
        .expect("orrery still present");
    let leaves: Vec<_> = layout.iter_leaves().collect();
    assert_eq!(leaves.len(), 3);
    assert_ne!(settings_after, workbench_after);
    assert_eq!(settings_after.len(), workbench_after.len());
    assert!(orrery_after != settings_after && orrery_after != workbench_after);
}

#[test]
fn reparent_leaf_refuses_self_move() {
    let mut layout = fixture_three_pane_frame();
    let workbench_path = vec![SplitChoice::First];
    assert!(!layout.reparent_leaf(&workbench_path, &workbench_path, InsertSide::Right,));
}

#[test]
fn reparent_leaf_refuses_when_target_is_not_a_leaf() {
    let mut layout = fixture_three_pane_frame();
    let workbench_path = vec![SplitChoice::First];
    assert!(!layout.reparent_leaf(&workbench_path, &[], InsertSide::Right));
}

#[test]
fn graph_bound_panes_are_classified_apart_from_window_chrome() {
    for c in [
        PaneContent::Orrery,
        PaneContent::Workbench,
        PaneContent::Gloss(Default::default()),
        PaneContent::Roster,
        PaneContent::Inspector,
        PaneContent::Tile(uuid::Uuid::nil()),
    ] {
        assert!(
            c.follows_active_graph(),
            "{} should follow the graph",
            c.tag()
        );
    }
    for c in [
        PaneContent::Comms,
        PaneContent::Registered(PaneKindId::new(kind::SETTINGS)),
        PaneContent::Registered(PaneKindId::new(kind::PUBLISHING)),
        PaneContent::Registered(PaneKindId::new(kind::SHARED_KNOT)),
    ] {
        assert!(
            !c.follows_active_graph(),
            "{} should be graph-independent",
            c.tag()
        );
    }
}

#[test]
fn retag_graph_bound_repoints_only_graph_bound_leaves() {
    let mut layout = fixture_three_pane_frame();
    let old = GraphId::from_uuid(uuid::Uuid::from_u128(0xc01));
    let new = GraphId::from_uuid(uuid::Uuid::from_u128(0xbeef));
    layout.retag_graph_bound(new);

    let by_pane = |id: u64| {
        layout
            .iter_leaves()
            .find(|(p, _, _)| p.0 == id)
            .map(|(_, _, g)| g)
            .unwrap()
    };
    assert_eq!(
        by_pane(1),
        new,
        "workbench (graph-bound) follows the new graph"
    );
    assert_eq!(
        by_pane(2),
        new,
        "orrery (graph-bound) follows the new graph"
    );
    assert_eq!(by_pane(3), old, "settings (window-chrome) stays put");
}

#[test]
fn retag_graph_bound_from_repoints_only_the_outgoing_graph() {
    let a = GraphId::from_uuid(uuid::Uuid::from_u128(0xa));
    let b = GraphId::from_uuid(uuid::Uuid::from_u128(0xb));
    let c = GraphId::from_uuid(uuid::Uuid::from_u128(0xc));
    let mut layout = FrisketLayout {
        id: FrisketId::new("content"),
        label: "content".to_string(),
        root: PaneNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: Box::new(PaneNode::Leaf {
                pane_id: PaneId(1),
                content: PaneContent::Orrery,
                graph_id: a,
            }),
            second: Box::new(PaneNode::Leaf {
                pane_id: PaneId(2),
                content: PaneContent::Orrery,
                graph_id: b,
            }),
        },
    };
    layout.retag_graph_bound_from(a, c);
    let by_pane = |id: u64| {
        layout
            .iter_leaves()
            .find(|(p, _, _)| p.0 == id)
            .map(|(_, _, g)| g)
            .unwrap()
    };
    assert_eq!(by_pane(1), c, "the outgoing-graph pane follows the switch");
    assert_eq!(by_pane(2), b, "the pane pinned to another graph stays put");
}

#[test]
fn dedupe_graph_panes_keeps_one_orrery_per_graph() {
    let a = GraphId::from_uuid(uuid::Uuid::from_u128(0xa));
    let b = GraphId::from_uuid(uuid::Uuid::from_u128(0xb));
    let mut layout = FrisketLayout {
        id: FrisketId::new("content"),
        label: "content".to_string(),
        root: PaneNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: Box::new(PaneNode::Split {
                axis: SplitAxis::Horizontal,
                ratio: 0.5,
                first: Box::new(PaneNode::Leaf {
                    pane_id: PaneId(1),
                    content: PaneContent::Orrery,
                    graph_id: a,
                }),
                second: Box::new(PaneNode::Leaf {
                    pane_id: PaneId(2),
                    content: PaneContent::Orrery,
                    graph_id: a,
                }),
            }),
            second: Box::new(PaneNode::Leaf {
                pane_id: PaneId(3),
                content: PaneContent::Orrery,
                graph_id: b,
            }),
        },
    };
    layout.dedupe_graph_panes();
    let leaves: Vec<(u64, GraphId)> = layout.iter_leaves().map(|(p, _, g)| (p.0, g)).collect();
    assert_eq!(leaves.len(), 2, "one Orrery pane per graph: {leaves:?}");
    assert!(
        leaves.iter().any(|(p, g)| *p == 1 && *g == a),
        "the first `a` pane kept"
    );
    assert!(
        leaves.iter().any(|(p, g)| *p == 3 && *g == b),
        "the `b` pane kept"
    );
    assert!(
        !leaves.iter().any(|(p, _)| *p == 2),
        "the duplicate `a` pane dropped"
    );
}
