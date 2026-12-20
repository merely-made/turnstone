use super::{
    ChromeBlueprint, ContextBinding, FrisketLayout, LayoutBranch, LayoutNode, NormalizationPolicy,
    PaneConfig, PaneContent, PaneId, PaneNode, PaneSource, PaneSpec, SourceRef, SpaceBlueprint,
    SpaceId,
};

pub fn blueprint_from_frisket(layout: &FrisketLayout) -> SpaceBlueprint {
    let mut panes = Vec::new();
    let tiled = project_node(&layout.root, &mut panes);
    SpaceBlueprint {
        id: SpaceId::new(layout.id.as_str()),
        label: layout.label.clone(),
        panes,
        tiled: Some(tiled),
        floating: Vec::new(),
        chrome: ChromeBlueprint::default(),
        normalization: NormalizationPolicy::default(),
    }
}

fn project_node(node: &PaneNode, panes: &mut Vec<PaneSpec>) -> LayoutNode {
    match node {
        PaneNode::Workspace(frame) => project_workspace(frame, frame.workspace.tiled(), panes),
        PaneNode::Leaf {
            pane_id,
            content,
            graph_id,
        } => {
            panes.push(project_spec(*pane_id, content, *graph_id));
            LayoutNode::Pane(*pane_id)
        },
        PaneNode::Split {
            axis,
            ratio,
            first,
            second,
        } => LayoutNode::Split {
            axis: *axis,
            children: vec![
                LayoutBranch {
                    fraction: *ratio,
                    tree: project_node(first, panes),
                },
                LayoutBranch {
                    fraction: 1.0 - *ratio,
                    tree: project_node(second, panes),
                },
            ],
        },
    }
}

fn project_workspace(
    frame: &super::workspace_bridge::OuterWorkspace,
    tree: &workbench::TileTree,
    panes: &mut Vec<PaneSpec>,
) -> LayoutNode {
    match tree {
        workbench::TileTree::Stack(stack) => {
            let children: Vec<_> = stack
                .tabs
                .iter()
                .filter_map(|tile| {
                    let (content, graph) = frame.panes.get(&tile.id.0)?;
                    let id = PaneId(tile.id.0);
                    panes.push(
                        frame
                            .descriptors
                            .get(&id.0)
                            .and_then(|v| serde_json::from_value(v.clone()).ok())
                            .unwrap_or_else(|| project_spec(id, content, *graph)),
                    );
                    Some(LayoutNode::Pane(id))
                })
                .collect();
            LayoutNode::Tabs {
                children,
                active: stack.active,
            }
        },
        workbench::TileTree::Split { axis, children } => LayoutNode::Split {
            axis: if *axis == workbench::SplitAxis::Row {
                super::SplitAxis::Horizontal
            } else {
                super::SplitAxis::Vertical
            },
            children: children
                .iter()
                .map(|child| LayoutBranch {
                    fraction: child.fraction,
                    tree: project_workspace(frame, &child.tree, panes),
                })
                .collect(),
        },
    }
}

fn project_spec(id: PaneId, content: &PaneContent, graph: super::GraphId) -> PaneSpec {
    let source = match content {
        PaneContent::Workbench | PaneContent::Orrery => SourceRef::Forme {
            graph,
            forme: incipit::forme::FormeRef::Identity(graph.0),
        },
        PaneContent::Tile(member) => SourceRef::Member {
            graph,
            member: *member,
        },
        content if content.follows_active_graph() => SourceRef::Graph(graph),
        _ => SourceRef::Application,
    };
    PaneSpec {
        id,
        kind: content.kind_id(),
        source: PaneSource::Fixed(source),
        context: ContextBinding::Own,
        config: PaneConfig::empty(format!("turnstone.{}", content.kind_id().as_str())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_preserves_leaf_identity_and_binary_ratios() {
        let layout = FrisketLayout {
            id: super::super::FrisketId::new("proof"),
            label: "proof".into(),
            root: PaneNode::Split {
                axis: super::super::SplitAxis::Horizontal,
                ratio: 0.7,
                first: Box::new(PaneNode::Leaf {
                    pane_id: PaneId(3),
                    content: PaneContent::Orrery,
                    graph_id: super::super::GraphId::nil(),
                }),
                second: Box::new(PaneNode::Leaf {
                    pane_id: PaneId(4),
                    content: PaneContent::Roster,
                    graph_id: super::super::GraphId::nil(),
                }),
            },
        };
        let blueprint = blueprint_from_frisket(&layout);

        assert_eq!(blueprint.tiled_panes(), vec![PaneId(3), PaneId(4)]);
        let LayoutNode::Split { children, .. } = blueprint.tiled.expect("split") else {
            panic!("legacy split projects as a blueprint split");
        };
        assert_eq!(children.len(), 2);
        assert!((children[0].fraction - 0.7).abs() < f32::EPSILON);
        assert!((children[1].fraction - 0.3).abs() < f32::EPSILON);
    }
}
