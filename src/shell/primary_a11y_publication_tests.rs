use super::PrimaryA11yFrame;
use accesskit::{Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate};

#[test]
fn repeated_a11y_publication_preserves_supplier_updates_and_placement_changes() {
    let id = uuid::Uuid::from_u128(1);
    let frame = PrimaryA11yFrame {
        update: TreeUpdate {
            tree_id: TreeId::ROOT,
            tree: Some(TreeInfo::new(NodeId(0))),
            nodes: vec![(NodeId(0), Node::new(Role::Window))],
            focus: NodeId(0),
        },
        visible: vec![id],
        placements: vec![(id, Rect::new(0.0, 20.0, 480.0, 340.0))],
        guests: Vec::new(),
        admissions: Default::default(),
        routes: Default::default(),
    };
    assert!(frame.same_native_publication(&frame.clone(), false));
    assert!(!frame.same_native_publication(&frame, true));
    let mut moved = frame.clone();
    moved.placements[0].1.x0 += 1.0;
    assert!(!moved.same_native_publication(&frame, false));
    let mut retired = frame.clone();
    retired.visible.clear();
    assert!(!retired.same_native_publication(&frame, false));
    let mut renamed = frame.clone();
    renamed.update.nodes[0].1.set_label("Renamed");
    assert!(!renamed.same_native_publication(&frame, false));
}
