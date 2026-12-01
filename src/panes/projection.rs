// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Project a [`FrisketLayout`] into a uxtree subtree. Split out of
//! `lib.rs` to keep the parent module under the workspace's 600-LOC
//! ceiling.

use accesskit::{Node, Role};
use uxtree::{UxTree, node_id_for_path};

use crate::panes::{
    FrisketLayout, LayoutNode, PaneContent, PaneId, PaneNode, SpaceBlueprint, pane_definition,
};

/// Project a [`FrisketLayout`] into a uxtree subtree describing the
/// pane structure.
///
/// Splits become `Role::Group` nodes annotated with axis + ratio in
/// their description. Leaves become `Role::Group` nodes labeled by
/// their `PaneContent` tag. The leaf nodes are addressable by stable
/// id (derived from their `PaneId`); the host can use those ids to
/// stitch each leaf's content subtree (workbench / orrery / â€¦) under
/// the corresponding leaf node, or render content separately while
/// keeping uxtree structurally aware of the layout.
pub fn project_frisket(layout: &FrisketLayout) -> UxTree {
    project_frisket_with(layout, |_, _| None)
}

pub(crate) fn pane_projection_ids(
    layout: &FrisketLayout,
) -> std::collections::HashMap<workbench::TileId, accesskit::NodeId> {
    fn visit(
        node: &PaneNode,
        path: &str,
        out: &mut std::collections::HashMap<workbench::TileId, accesskit::NodeId>,
    ) {
        match node {
            PaneNode::Leaf { pane_id, .. } => {
                out.insert(
                    workbench::TileId(pane_id.0),
                    node_id_for_path(&format!("{path}/pane/{}", pane_id.0)),
                );
            },
            PaneNode::Workspace(frame) => {
                for id in frame.panes.keys() {
                    out.insert(
                        workbench::TileId(*id),
                        node_id_for_path(&format!("{path}/pane/{id}")),
                    );
                }
            },
            PaneNode::Split { first, second, .. } => {
                visit(first, &format!("{path}/split/first"), out);
                visit(second, &format!("{path}/split/second"), out);
            },
        }
    }
    let mut out = std::collections::HashMap::new();
    visit(
        &layout.root,
        &format!("frisket/{}", layout.id.as_str()),
        &mut out,
    );
    out
}

/// Project a frame layout, calling `content_for` at each leaf to ask
/// for a content subtree to attach. The returned subtree's root becomes
/// the leaf's accesskit child; its nodes are merged into the frame's
/// node list. Resolver returning `None` leaves the leaf empty (same as
/// [`project_frisket`]).
///
/// Use this when the host wants the frame's leaf nodes to actually
/// carry their content's a11y / automation tree (workbench in pane 1,
/// orrery in pane 2, â€¦) rather than tracking parallel subtrees.
pub fn project_frisket_with<F>(layout: &FrisketLayout, mut content_for: F) -> UxTree
where
    F: FnMut(&PaneContent, PaneId) -> Option<UxTree>,
{
    let mut nodes = Vec::new();
    let root_path = format!("frisket/{}", layout.id.as_str());
    let root_id = node_id_for_path(&root_path);

    let root_child = project_node(&layout.root, &root_path, &mut nodes, &mut content_for);

    let mut root = Node::new(Role::Group);
    root.set_label(layout.label.clone());
    root.set_children(vec![root_child]);
    nodes.push((root_id, root));

    tracing::debug!(
        frame_id = %layout.id.as_str(),
        node_count = nodes.len(),
        "projected FrisketLayout into uxtree subtree"
    );

    UxTree {
        root: root_id,
        nodes,
    }
}

/// Project the active tiled branch of a [`SpaceBlueprint`]. The durable
/// blueprint remains the tree authority; this emits only the part that may
/// receive accessibility focus now. Inactive tab children deliberately do not
/// enter the tree, matching the compositor's active-surface projection.
pub fn project_space_blueprint(space: &SpaceBlueprint) -> UxTree {
    project_space_blueprint_with_float_layer(space, true)
}

/// As [`project_space_blueprint`], with the transient float-layer visibility
/// supplied by the host. Pinned floats remain in the accessibility tree when
/// ordinary floats are hidden, exactly as they remain in the compositor.
pub fn project_space_blueprint_with_float_layer(
    space: &SpaceBlueprint,
    float_layer_visible: bool,
) -> UxTree {
    let mut nodes = Vec::new();
    let root_path = format!("space/{}", space.id.as_str());
    let root_id = node_id_for_path(&root_path);
    let mut children: Vec<_> = space
        .tiled
        .as_ref()
        .map(|tree| project_blueprint_node(space, tree, &root_path, &mut nodes))
        .into_iter()
        .collect();
    children.extend(
        space
            .visible_floating_panes(float_layer_visible)
            .into_iter()
            .map(|floating| project_blueprint_pane(space, floating.pane, &root_path, &mut nodes)),
    );
    let mut root = Node::new(Role::Group);
    root.set_label(space.label.clone());
    root.set_children(children);
    nodes.push((root_id, root));
    UxTree {
        root: root_id,
        nodes,
    }
}

fn project_node<F>(
    node: &PaneNode,
    path: &str,
    nodes: &mut Vec<(accesskit::NodeId, Node)>,
    content_for: &mut F,
) -> accesskit::NodeId
where
    F: FnMut(&PaneContent, PaneId) -> Option<UxTree>,
{
    match node {
        PaneNode::Workspace(frame) => {
            fn active(tree: &workbench::TileTree, out: &mut Vec<workbench::TileId>) {
                match tree {
                    workbench::TileTree::Stack(stack) => {
                        if let Some(tile) = stack.tabs.get(stack.active) {
                            out.push(tile.id);
                        }
                    },
                    workbench::TileTree::Split { children, .. } => {
                        for child in children {
                            active(&child.tree, out);
                        }
                    },
                }
            }
            let mut ids = Vec::new();
            active(frame.workspace.tiled(), &mut ids);
            ids.extend(
                frame
                    .workspace
                    .visible_floating(true)
                    .iter()
                    .map(|f| f.tile.id),
            );
            let children = ids
                .into_iter()
                .filter_map(|id| {
                    let (content, graph_id) = frame.panes.get(&id.0)?;
                    Some(project_node(
                        &PaneNode::Leaf {
                            pane_id: PaneId(id.0),
                            content: content.clone(),
                            graph_id: *graph_id,
                        },
                        path,
                        nodes,
                        content_for,
                    ))
                })
                .collect::<Vec<_>>();
            let id = node_id_for_path(&format!("{path}/workspace"));
            let mut group = Node::new(Role::Group);
            group.set_label("Workspace");
            group.set_children(children);
            nodes.push((id, group));
            id
        },
        PaneNode::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let split_path = format!("{path}/split");
            let split_id = node_id_for_path(&split_path);
            let first_id = project_node(first, &format!("{split_path}/first"), nodes, content_for);
            let second_id =
                project_node(second, &format!("{split_path}/second"), nodes, content_for);

            let mut split_node = Node::new(Role::Group);
            split_node.set_description(format!("split {:?} ratio={ratio:.2}", axis));
            split_node.set_children(vec![first_id, second_id]);
            nodes.push((split_id, split_node));
            split_id
        },
        PaneNode::Leaf {
            pane_id, content, ..
        } => {
            let leaf_path = format!("{path}/pane/{}", pane_id.0);
            let leaf_id = node_id_for_path(&leaf_path);

            let mut leaf_children = Vec::new();
            if let Some(content_tree) = content_for(content, *pane_id) {
                leaf_children.push(content_tree.root);
                nodes.extend(content_tree.nodes);
            }

            let mut leaf_node = Node::new(Role::Group);
            leaf_node.set_label(content.display_label().into_owned());
            leaf_node.set_children(leaf_children);
            nodes.push((leaf_id, leaf_node));
            leaf_id
        },
    }
}

fn project_blueprint_node(
    space: &SpaceBlueprint,
    node: &LayoutNode,
    path: &str,
    nodes: &mut Vec<(accesskit::NodeId, Node)>,
) -> accesskit::NodeId {
    match node {
        LayoutNode::Pane(pane) => project_blueprint_pane(space, *pane, path, nodes),
        LayoutNode::Split { axis, children } => {
            let split_path = format!("{path}/split");
            let split_id = node_id_for_path(&split_path);
            let children: Vec<_> = children
                .iter()
                .enumerate()
                .map(|(index, branch)| {
                    project_blueprint_node(
                        space,
                        &branch.tree,
                        &format!("{split_path}/{index}"),
                        nodes,
                    )
                })
                .collect();
            let mut split = Node::new(Role::Group);
            split.set_description(format!("split {:?} branches={}", axis, children.len()));
            split.set_children(children);
            nodes.push((split_id, split));
            split_id
        },
        LayoutNode::Tabs { children, active } => {
            let tabs_path = format!("{path}/tabs");
            let tabs_id = node_id_for_path(&tabs_path);
            let active = (*active).min(children.len().saturating_sub(1));
            let active_child = children.get(active).map(|child| {
                project_blueprint_node(space, child, &format!("{tabs_path}/{active}"), nodes)
            });
            let mut tabs = Node::new(Role::Group);
            tabs.set_description(format!("tabs active={active}"));
            tabs.set_children(active_child.into_iter().collect::<Vec<_>>());
            nodes.push((tabs_id, tabs));
            tabs_id
        },
        LayoutNode::Grid {
            children, columns, ..
        } => {
            let grid_path = format!("{path}/grid");
            let grid_id = node_id_for_path(&grid_path);
            let children: Vec<_> = children
                .iter()
                .enumerate()
                .map(|(index, child)| {
                    project_blueprint_node(space, child, &format!("{grid_path}/{index}"), nodes)
                })
                .collect();
            let mut grid = Node::new(Role::Group);
            grid.set_description(format!("grid columns={columns}"));
            grid.set_children(children);
            nodes.push((grid_id, grid));
            grid_id
        },
    }
}

fn project_blueprint_pane(
    space: &SpaceBlueprint,
    pane: PaneId,
    path: &str,
    nodes: &mut Vec<(accesskit::NodeId, Node)>,
) -> accesskit::NodeId {
    let leaf_path = format!("{path}/pane/{}", pane.0);
    let leaf_id = node_id_for_path(&leaf_path);
    let mut leaf = Node::new(Role::Group);
    let label = space
        .pane(pane)
        .and_then(|spec| pane_definition(spec.kind.as_str()))
        .map(|definition| definition.display_name.to_string())
        .unwrap_or_else(|| format!("pane {}", pane.0));
    leaf.set_label(label);
    nodes.push((leaf_id, leaf));
    leaf_id
}
