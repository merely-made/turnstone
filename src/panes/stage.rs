pub use super::workspace_bridge::OuterWorkspace;
use super::{
    FrisketLayout, GraphId, PaneContent, PaneId, PaneNode, is_utility_drawer_kind, kind,
    workspace_bridge,
};
use workbench::{TileId, TileTree, Workspace};

pub fn presentation(frame: &OuterWorkspace, maximize: Option<PaneId>) -> Workspace {
    let mut workspace = frame.workspace.clone();
    for (id, (content, _)) in &frame.panes {
        if let Some(tile) = workspace.tile_mut(TileId(*id)) {
            if tile.title == content.tag()
                || matches!(
                    tile.title.as_str(),
                    "orrery" | "Orrery" | "inspector" | "Inspector" | "workbench" | "Workbench"
                )
            {
                tile.title = content.display_label().into_owned();
            }
        }
    }
    if let Some(id) = maximize {
        if let Some(tile) = workspace.find(TileId(id.0)).cloned() {
            workspace = Workspace::new(TileTree::single(tile));
        }
    }
    workspace
}

impl FrisketLayout {
    pub fn for_root(root: &str, graph: GraphId) -> Self {
        let mut layout = Self::default();
        layout.retag_graph_bound(graph);
        if root == kind::WORKBENCH {
            layout.summon_in_stack(
                PaneId(0),
                PaneNode::Leaf {
                    pane_id: PaneId(1),
                    content: PaneContent::Workbench,
                    graph_id: graph,
                },
            );
        }
        layout
    }

    pub fn drawer_tile(&self, exclude: Option<PaneId>) -> Option<PaneId> {
        fn find_stack(
            tree: &workbench::TileTree,
            panes: &std::collections::BTreeMap<u64, (PaneContent, GraphId)>,
            exclude: Option<PaneId>,
        ) -> Option<PaneId> {
            match tree {
                workbench::TileTree::Stack(stack) => {
                    let all_drawer = !stack.tabs.is_empty()
                        && stack.tabs.iter().all(|tile| {
                            panes.get(&tile.id.0).is_some_and(|(content, _)| {
                                crate::panes::is_utility_drawer_kind(content.kind_id().as_str())
                            })
                        });
                    if !all_drawer {
                        return None;
                    }
                    stack
                        .tabs
                        .iter()
                        .map(|tile| PaneId(tile.id.0))
                        .find(|pane| Some(*pane) != exclude)
                },
                workbench::TileTree::Split { children, .. } => children
                    .iter()
                    .rev()
                    .find_map(|child| find_stack(&child.tree, panes, exclude)),
            }
        }
        let frame = self.outer_workspace().ok()?;
        find_stack(frame.workspace.tiled(), &frame.panes, exclude)
    }

    pub fn toggle_existing(
        &mut self,
        pane: PaneId,
        main: PaneId,
        beside: PaneId,
    ) -> Result<(), String> {
        let existing_drawer = self.drawer_tile(Some(pane));
        let frame = self.workspace_mut().ok_or("No workspace")?;
        let visible = frame.active_ids().contains(&TileId(pane.0));
        let is_tool = |id: PaneId| {
            frame
                .panes
                .get(&id.0)
                .is_some_and(|(content, _)| is_utility_drawer_kind(content.kind_id().as_str()))
        };
        let drawer = is_tool(pane);
        if drawer && !visible && existing_drawer.is_none() {
            return dock_drawer(frame, pane, None);
        }
        let before_drawer = is_tool(beside);
        let stack = |id: PaneId| {
            let tree = frame.workspace.tiled();
            let path = workspace_bridge::path_for(tree, TileId(id.0))?;
            let workbench::TileTree::Stack(stack) = workspace_bridge::tree_at(tree, &path)? else {
                return None;
            };
            Some(workbench::DropTarget::Stack {
                stack: workspace_bridge::path_indices(&path),
                index: stack.tabs.len(),
            })
        };
        let target = if visible {
            stack(main).ok_or("Main pane is not tiled")?
        } else if drawer && let Some(target) = existing_drawer.and_then(stack) {
            target
        } else {
            workbench::DropTarget::Edge {
                tile: workbench::TileId(beside.0),
                edge: if before_drawer {
                    workbench::Edge::Left
                } else {
                    workbench::Edge::Right
                },
            }
        };
        frame.apply(
            &workbench::TileEvent::Dragged {
                tile: TileId(pane.0),
                to: target,
            }
            .into(),
        )?;
        Ok(())
    }
}

fn dock_drawer(
    frame: &mut OuterWorkspace,
    pane: PaneId,
    new: Option<(PaneContent, GraphId)>,
) -> Result<(), String> {
    use workbench::{SplitAxis, TileBranch};
    let mut next = frame.clone();
    let drawer = match new {
        Some((content, owner)) => {
            if next.panes.contains_key(&pane.0) {
                return Err("Pane identity is already in use".into());
            }
            let tile = OuterWorkspace::tile(pane.0, content.display_label().into_owned());
            next.panes.insert(pane.0, (content, owner));
            tile
        },
        None => next
            .workspace
            .tiled_mut()
            .take_tile(TileId(pane.0))
            .ok_or("The drawer must be tiled")?,
    };
    let tree = next.workspace.tiled_mut();
    if tree.is_empty() {
        return Err("A drawer needs a content pane".into());
    }
    let content = std::mem::replace(tree, TileTree::empty());
    *tree = TileTree::split(
        SplitAxis::Row,
        vec![
            TileBranch {
                fraction: 0.5,
                tree: content,
            },
            TileBranch {
                fraction: 0.5,
                tree: TileTree::single(drawer),
            },
        ],
    );
    next.validate()?;
    *frame = next;
    Ok(())
}

pub fn event_pane(event: &workbench::WorkspaceEvent) -> Option<PaneId> {
    use workbench::{TileEvent, WorkspaceEvent};
    match event {
        WorkspaceEvent::Tile(
            TileEvent::Activated(id) | TileEvent::Closed(id) | TileEvent::Dragged { tile: id, .. },
        ) => Some(PaneId(id.0)),
        WorkspaceEvent::Float(event) => Some(PaneId(match event {
            workbench::FloatEvent::Float { tile, .. }
            | workbench::FloatEvent::Dock { tile, .. }
            | workbench::FloatEvent::SetRect { tile, .. }
            | workbench::FloatEvent::SetConstraints { tile, .. }
            | workbench::FloatEvent::SetPinned { tile, .. }
            | workbench::FloatEvent::SetVisible { tile, .. }
            | workbench::FloatEvent::Raise(tile) => tile.0,
        })),
        _ => None,
    }
}

impl FrisketLayout {
    pub fn pane_for_kind(&self, id: &str) -> Option<PaneId> {
        self.iter_leaves()
            .find_map(|(pane, content, _)| (content.kind_id().as_str() == id).then_some(pane))
    }

    pub fn showing(&self, pane: PaneId) -> bool {
        self.outer_workspace()
            .is_ok_and(|frame| frame.active_ids().contains(&TileId(pane.0)))
    }

    pub fn activate(&mut self, pane: PaneId) -> Result<(), String> {
        if !self.outer_workspace()?.panes.contains_key(&pane.0) {
            return Err("That pane is no longer in this workspace".into());
        }
        self.apply_workspace(&workbench::TileEvent::Activated(TileId(pane.0)).into())?;
        Ok(())
    }

    pub fn place_tool(
        &mut self,
        anchor: Option<PaneId>,
        pane: PaneId,
        content: PaneContent,
        graph_id: GraphId,
    ) -> bool {
        let id = content.kind_id();
        let drawer = is_utility_drawer_kind(id.as_str());
        let stack = drawer.then(|| self.drawer_tile(None)).flatten();
        if drawer && stack.is_none() {
            return self
                .workspace_mut()
                .is_some_and(|frame| dock_drawer(frame, pane, Some((content, graph_id))).is_ok());
        }
        let leaf = PaneNode::Leaf {
            pane_id: pane,
            content,
            graph_id,
        };
        if let Some(target) = stack {
            return self.summon_in_stack(target, leaf);
        }
        let beside_drawer = id.as_str() == kind::COMMS
            && anchor.is_some_and(|pane| {
                self.iter_leaves().any(|(id, other, _)| {
                    id == pane && is_utility_drawer_kind(other.kind_id().as_str())
                })
            });
        let side = if beside_drawer {
            super::InsertSide::Left
        } else {
            super::InsertSide::Right
        };
        let path = anchor
            .and_then(|id| super::path_for_pane_id(&self.root, id))
            .unwrap_or_default();
        self.summon_leaf(&path, side, leaf)
    }
}

pub const CAMBIUM_SHEET: &str = include_str!(concat!(env!("OUT_DIR"), "/cambium_host.css"));

pub fn frame_rules(zoom: f32) -> String {
    format!(
        "\
        .frisket-tabbar {{ background:var(--tabard-color-surface); border-bottom:1px solid var(--tabard-color-surface-2); box-sizing:border-box; height:auto; flex-basis:auto; min-height:{:.2}px; overflow:hidden; padding:{:.2}px {:.2}px 0; }}\n\
        .frisket-tab {{ box-sizing:border-box;max-width:{:.2}px; color:var(--tabard-color-text); background:var(--tabard-color-surface-2); padding:{:.2}px {:.2}px; font-size:{:.2}px; line-height:1.35; }}\n\
        .frisket-tab.active {{ color:var(--tabard-color-text-header); background:var(--tabard-color-bg); }}\n\
        .frisket-tabbar[data-main-view-header=true] {{ display:none; }}\n\
        .frisket-close {{ box-sizing:border-box; line-height:1.2; color:var(--tabard-color-text-dim); font-size:{:.2}px; width:{:.2}px; flex-basis:{:.2}px; min-height:{:.2}px; height:auto; padding:{:.2}px 0; }}\n\
        .frisket-divider {{ flex-basis:1px; color:var(--tabard-color-text); background:var(--tabard-color-surface-2); border:0; box-sizing:border-box; }}\n\
        .frisket-divider[aria-orientation=vertical] {{ border-left-width:1px; }}\n\
        .frisket-divider[aria-orientation=horizontal] {{ border-top-width:1px; }}\n\
        .frisket-content {{ background:transparent; }}\n\
        .turnstone-window-root {{ background:var(--tabard-color-bg); }}\n",
        cambium::ShellMetrics::DOCUMENT_ROW_HEIGHT * zoom,
        2.0 * zoom,
        2.0 * zoom,
        168.0 * zoom,
        3.0 * zoom,
        3.0 * zoom,
        cambium::ShellMetrics::INTERFACE_FONT_SIZE * zoom,
        cambium::ShellMetrics::INTERFACE_FONT_SIZE * zoom,
        20.0 * zoom,
        20.0 * zoom,
        20.0 * zoom,
        2.0 * zoom,
    )
}

pub fn empty_read<S: 'static>(command: &str) -> cambium::ShellSlot<S> {
    let message = format!("Select a document in Map, then choose {command}.");
    Box::new(cambium::el("div", message).attr("class", "pane-empty"))
}
