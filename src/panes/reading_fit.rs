use super::{PaneMinimum, PaneMinimums, kind, pane_definition};
use platen::TreeGeometry;
use uuid::Uuid;

pub fn compact_reading(
    tree: &TreeGeometry,
    focus: Option<Uuid>,
    size: (f32, f32),
    scale: f32,
    minimums: &PaneMinimums,
) -> Option<TreeGeometry> {
    if !matches!(tree, TreeGeometry::Split { .. }) {
        return None;
    }
    let minimum = minimums
        .get(kind::WORKBENCH)
        .copied()
        .unwrap_or_else(|| pane_definition(kind::WORKBENCH).unwrap().minimum());
    if fits(tree, size, scale, minimum) {
        return None;
    }
    let members = tree.members();
    let active = focus
        .or_else(|| first_active(tree))
        .and_then(|id| members.iter().position(|m| *m == id))
        .unwrap_or(0);
    Some(TreeGeometry::Stack { members, active })
}

fn first_active(tree: &TreeGeometry) -> Option<Uuid> {
    match tree {
        TreeGeometry::Stack { members, active } => members.get(*active).copied(),
        TreeGeometry::Split { children, .. } => {
            children.iter().find_map(|child| first_active(&child.node))
        },
    }
}

fn fits(
    tree: &TreeGeometry,
    (width, height): (f32, f32),
    scale: f32,
    minimum: PaneMinimum,
) -> bool {
    match tree {
        TreeGeometry::Stack { .. } => minimum.fits((width, height), scale),
        TreeGeometry::Split { axis, children } => super::fit::split_fits(
            children,
            (*axis).into(),
            (width, height),
            |child| child.fraction,
            |child, size| fits(&child.node, size, scale, minimum),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use platen::{Axis, TreeBranch};

    #[test]
    fn a_constrained_reading_keeps_inactive_tabs_and_the_focused_occurrence() {
        let [a, b, c] = [1, 2, 3].map(Uuid::from_u128);
        let tree = TreeGeometry::Split {
            axis: Axis::Column,
            children: vec![
                TreeBranch {
                    fraction: 0.5,
                    node: TreeGeometry::Stack {
                        members: vec![a, b],
                        active: 1,
                    },
                },
                TreeBranch {
                    fraction: 0.5,
                    node: TreeGeometry::leaf(c),
                },
            ],
        };
        let fit = |height, focus| {
            compact_reading(&tree, focus, (450., height), 1., &PaneMinimums::default())
        };
        assert_eq!(
            fit(320., Some(c)),
            Some(TreeGeometry::Stack {
                members: vec![a, b, c],
                active: 2
            })
        );
        assert_eq!(
            fit(320., None),
            Some(TreeGeometry::Stack {
                members: vec![a, b, c],
                active: 1
            })
        );
        assert_eq!(fit(321., Some(c)), None);
    }
}
