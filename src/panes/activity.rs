use super::workspace_bridge::{TurnstonePanes, active_at, path_for, tree_at};
use super::{
    FrisketLayout, GraphId, PaneContent, PaneId, PaneKindId, is_utility_drawer_kind,
    legacy_pane_content,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use workbench::{
    DropTarget, Edge, TabStack, TileEvent, TileId, TileTree, WorkbenchOutcome, WorkspaceEvent,
};

type Stations = platen::panes::PaneWorkspace<(PaneContent, GraphId), TurnstonePanes>;

/// Turnstone placement metadata lives beside (not in) private pane state.
/// The anchor names a stack by a surviving tab. A path would change on a
/// split, and WorkspaceRecord::current is the keyboard focus, not the base.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OuterWorkspace {
    #[serde(flatten, deserialize_with = "read_stations")]
    stations: Stations,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<TileId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    activity_tabs: BTreeSet<u64>,
}

// Flattening buffers JSON keys as strings. Give Platen its ordinary JSON
// deserializer so the numeric keys in its pane and descriptor maps round-trip.
fn read_stations<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Stations, D::Error> {
    serde_json::from_value(serde_json::Value::deserialize(d)?).map_err(serde::de::Error::custom)
}

impl std::ops::Deref for OuterWorkspace {
    type Target = Stations;
    fn deref(&self) -> &Stations {
        &self.stations
    }
}
impl std::ops::DerefMut for OuterWorkspace {
    fn deref_mut(&mut self) -> &mut Stations {
        &mut self.stations
    }
}

impl From<Stations> for OuterWorkspace {
    fn from(stations: Stations) -> Self {
        let mut frame = Self {
            stations,
            base: None,
            activity_tabs: BTreeSet::new(),
        };
        frame.repair();
        frame
    }
}

impl OuterWorkspace {
    pub fn single(id: u64, title: String, pane: (PaneContent, GraphId)) -> Self {
        Stations::single(id, title, pane).into()
    }

    pub fn tile(id: u64, title: String) -> workbench::Tile {
        Stations::tile(id, title)
    }

    // Old records have no role. Prefer the original Map/Read station, then
    // the oldest surviving stage pane. Never consult focus or screen position.
    fn anchor(&self) -> Option<TileId> {
        let tree = self.workspace.tiled();
        self.base.filter(|id| tree.find(*id).is_some()).or_else(|| {
            tree.tiles().into_iter().map(|t| t.id).min_by_key(|id| {
                let priority = match self.panes.get(&id.0) {
                    Some((PaneContent::Orrery | PaneContent::Workbench, _)) => 0,
                    _ if self.drawer_kind(*id) => 2,
                    _ => 1,
                };
                (priority, id.0)
            })
        })
    }

    pub(super) fn drawer_kind(&self, id: TileId) -> bool {
        !self.activity_tabs.contains(&id.0)
            && self
                .panes
                .get(&id.0)
                .is_some_and(|(p, _)| is_utility_drawer_kind(p.kind_id().as_str()))
    }

    pub fn base_tab(&self, id: TileId) -> bool {
        self.base_stack()
            .is_some_and(|s| s.tabs.iter().any(|t| t.id == id))
    }

    pub fn rail_tab(&self, id: TileId) -> bool {
        self.activity_tabs.contains(&id.0)
    }

    pub(super) fn as_drawer(&mut self, pane: PaneId) {
        self.activity_tabs.remove(&pane.0);
    }

    pub(super) fn base_stack(&self) -> Option<&TabStack> {
        let tree = self.workspace.tiled();
        let TileTree::Stack(stack) = tree_at(tree, &path_for(tree, self.anchor()?)?)? else {
            return None;
        };
        Some(stack)
    }

    pub(crate) fn base_uses_rail(&self) -> bool {
        self.base_stack()
            .is_some_and(|stack| stack.tabs.iter().any(|t| self.rail_tab(t.id)))
    }

    pub fn base_pane(&self) -> Option<PaneId> {
        let stack = self.base_stack()?;
        Some(PaneId(stack.tabs.get(stack.active)?.id.0))
    }

    fn peer(&self, moving: TileId) -> Option<TileId> {
        if self.anchor()? != moving {
            return None;
        }
        self.base_stack()?
            .tabs
            .iter()
            .map(|t| t.id)
            .find(|id| *id != moving)
    }

    pub(super) fn repair(&mut self) {
        self.activity_tabs
            .retain(|id| self.stations.panes.contains_key(id));
        self.base = self.anchor();
    }

    /// # Errors
    /// Reject unplaced stations and stale role references on restore.
    pub fn validate(&self) -> Result<(), String> {
        self.stations.validate()?;
        if self
            .base
            .is_some_and(|id| self.workspace.tiled().find(id).is_none())
            || self
                .activity_tabs
                .iter()
                .any(|id| !self.panes.contains_key(id))
        {
            return Err("Workspace has a missing activity station".into());
        }
        Ok(())
    }

    /// # Errors
    /// Returns the workspace error without moving the base if Platen refuses.
    pub fn apply(&mut self, event: &WorkspaceEvent) -> Result<WorkbenchOutcome, String> {
        let peer = match event {
            WorkspaceEvent::Tile(TileEvent::Dragged { tile, .. } | TileEvent::Closed(tile))
            | WorkspaceEvent::Float(workbench::FloatEvent::Float { tile, .. }) => self.peer(*tile),
            _ => None,
        };
        let outcome = self.stations.apply(event)?;
        if outcome.changed() {
            self.base = peer.or(self.base);
            self.repair();
        }
        Ok(outcome)
    }

    pub fn take(&mut self, id: u64) -> Option<(PaneContent, GraphId)> {
        let peer = self.peer(TileId(id));
        let pane = self.stations.take(id)?;
        self.base = peer.or(self.base);
        self.repair();
        Some(pane)
    }

    /// # Errors
    /// A missing source or an invalid destination leaves both layouts unchanged.
    pub fn transfer_to(
        &mut self,
        dest: &mut Self,
        id: u64,
        target: Option<u64>,
    ) -> Result<(), String> {
        let peer = self.peer(TileId(id));
        self.stations.transfer_to(&mut dest.stations, id, target)?;
        if self.activity_tabs.remove(&id) {
            dest.activity_tabs.insert(id);
        }
        self.base = peer.or(self.base);
        self.repair();
        dest.repair();
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActivityPlacement {
    Base,
    Beside,
    Window,
    Drop(DropTarget),
}

type ActivityZone = ((f32, f32, f32, f32), DropTarget);

impl FrisketLayout {
    /// Both hosts use painted body rectangles. The middle adds a tab; the
    /// edges split. A compact switcher's synthetic paths are never targets.
    pub fn activity_zones(
        &self,
        tile: TileId,
        (x, y, w, h): (f32, f32, f32, f32),
    ) -> Option<[ActivityZone; 5]> {
        let (stack, index) = self.tab_position(tile)?;
        let edge = |edge| DropTarget::Edge { tile, edge };
        Some([
            ((x, y, w * 0.25, h), edge(Edge::Left)),
            ((x + w * 0.75, y, w * 0.25, h), edge(Edge::Right)),
            ((x + w * 0.25, y, w * 0.5, h * 0.25), edge(Edge::Top)),
            (
                (x + w * 0.25, y + h * 0.75, w * 0.5, h * 0.25),
                edge(Edge::Bottom),
            ),
            (
                (x + w * 0.25, y + h * 0.25, w * 0.5, h * 0.5),
                DropTarget::Stack {
                    stack,
                    index: index + 1,
                },
            ),
        ])
    }

    pub fn tab_position(&self, tile: TileId) -> Option<(workbench::TilePath, usize)> {
        let frame = self.outer_workspace().ok()?;
        let tree = frame.workspace.tiled();
        let path = path_for(tree, tile)?;
        let TileTree::Stack(stack) = tree_at(tree, &path)? else {
            return None;
        };
        Some((
            super::workspace_bridge::path_indices(&path),
            stack.tabs.iter().position(|t| t.id == tile)?,
        ))
    }

    pub fn base_activity(&self) -> Option<PaneKindId> {
        let frame = self.outer_workspace().ok()?;
        Some(frame.panes.get(&frame.base_pane()?.0)?.0.kind_id())
    }

    pub fn is_base_activity(&self, pane: PaneId) -> bool {
        let id = TileId(pane.0);
        self.outer_workspace()
            .is_ok_and(|f| f.rail_tab(id) && f.base_tab(id))
    }

    pub fn tool_instance(&self, role: &str) -> Option<PaneId> {
        self.iter_leaves().find_map(|(id, pane, _)| {
            (pane.kind_id().as_str() == role && !self.is_base_activity(id)).then_some(id)
        })
    }

    pub fn in_base(&self, pane: PaneId) -> bool {
        self.outer_workspace()
            .is_ok_and(|f| f.base_tab(TileId(pane.0)))
    }

    pub fn base_graph(&self) -> Option<GraphId> {
        let frame = self.outer_workspace().ok()?;
        let stack = frame.base_stack()?;
        std::iter::once(stack.tabs.get(stack.active)?)
            .chain(&stack.tabs)
            .filter_map(|tile| frame.panes.get(&tile.id.0))
            .find_map(|(_, id)| (*id != GraphId::nil()).then_some(*id))
    }

    /// Allocate only for a new showing. Build on a candidate so an invalid
    /// destination cannot consume an identity or change the visible selection.
    ///
    /// # Errors
    /// Refuses a missing destination, an unknown role, or an invalid layout.
    /// Window requests are handled by the host, never by a local split.
    pub fn place_activity(
        &mut self,
        role: &str,
        graph: GraphId,
        next: &mut u64,
        placement: ActivityPlacement,
    ) -> Result<PaneId, String> {
        use ActivityPlacement::*;
        let mut frame = self.outer_workspace()?.into_owned();
        frame.repair();
        if placement == Base
            && let Some(stack) = frame.base_stack()
        {
            let existing = stack
                .tabs
                .get(stack.active)
                .into_iter()
                .chain(&stack.tabs)
                .find(|tile| {
                    frame.panes.get(&tile.id.0).is_some_and(|(pane, owner)| {
                        pane.kind_id().as_str() == role
                            && (!pane.follows_active_graph() || *owner == graph)
                    })
                });
            if let Some(id) = existing.map(|tile| tile.id) {
                frame.apply(&TileEvent::Activated(id).into())?;
                frame.activity_tabs.insert(id.0);
                self.root = super::PaneNode::Workspace(Box::new(frame));
                return Ok(PaneId(id.0));
            }
        }
        let content = legacy_pane_content(&PaneKindId::new(role)).ok_or("Unknown activity")?;
        let owner = if content.follows_active_graph() {
            graph
        } else {
            GraphId::nil()
        };
        let id = *next;
        let after = id.checked_add(1).ok_or("No pane identity available")?;
        let title = content.display_label().into_owned();
        let payload = (content, owner);
        let base = frame.base_pane();
        let placed = match placement {
            Base => {
                if let Some(target) = base {
                    frame.insert_in_stack(target.0, id, title, payload)
                } else {
                    frame.insert_beside(id, Edge::Right, id, title, payload)
                }
            },
            Beside => frame.insert_beside(
                base.ok_or("Missing base")?.0,
                Edge::Right,
                id,
                title,
                payload,
            ),
            Drop(DropTarget::Edge { tile, edge }) => {
                if !frame.active_tiled_ids().contains(&tile) {
                    return Err("Drop target has changed".into());
                }
                frame.insert_beside(tile.0, edge, id, title, payload)
            },
            Drop(DropTarget::Stack { stack, index }) => {
                let path = super::workspace_bridge::choices(&stack.0);
                let target = active_at(&frame, &path).ok_or("Missing stack")?;
                let TileTree::Stack(tabs) =
                    tree_at(frame.workspace.tiled(), &path).ok_or("Missing stack")?
                else {
                    return Err("Missing stack".into());
                };
                if index > tabs.tabs.len() {
                    return Err("Missing tab position".into());
                }
                if !frame.insert_in_stack(target.0, id, title, payload) {
                    return Err("Cannot insert tab".into());
                }
                frame.apply(
                    &TileEvent::Dragged {
                        tile: TileId(id),
                        to: DropTarget::Stack { stack, index },
                    }
                    .into(),
                )?;
                frame.apply(&TileEvent::Activated(TileId(id)).into())?;
                true
            },
            Window | Drop(DropTarget::Outside) => {
                return Err("Window placement requires a host".into());
            },
        };
        if !placed {
            return Err("Activity could not be placed".into());
        }
        frame.activity_tabs.insert(id);
        frame.repair();
        frame.validate()?;
        self.root = super::PaneNode::Workspace(Box::new(frame));
        *next = after;
        Ok(PaneId(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panes::{StageProjection, WorkspaceRecord, kind};
    use ActivityPlacement::*;

    #[test]
    fn left_split_focus_and_compact_projection_never_elect_the_base() {
        let graph = GraphId::new();
        let mut record = WorkspaceRecord::new(kind::WORKBENCH, graph);
        let reader = record.current;
        let left = record
            .activity(
                kind::GRAPH,
                graph,
                Drop(DropTarget::Edge {
                    tile: TileId(reader.0),
                    edge: Edge::Left,
                }),
            )
            .unwrap();
        assert!(record.layout.set_split_ratio(&[], 0.72));
        let ratio = record.layout.split_at(&[]).unwrap();
        assert_eq!(record.current, left);
        assert_eq!(
            record.layout.base_activity().unwrap().as_str(),
            kind::WORKBENCH
        );
        let saved = serde_json::to_value(&record).unwrap();
        let mut record = WorkspaceRecord::restore(saved.clone(), graph).unwrap();
        assert_eq!(record.current, left);
        let inspector = record.activity(kind::INSPECTOR, graph, Base).unwrap();
        assert!(record.layout.showing(left));
        assert!(!record.layout.showing(reader));
        let frame = record.layout.outer_workspace().unwrap();
        let compact = StageProjection::measure(
            &frame,
            Some(inspector),
            None,
            (300., 400.),
            1.,
            &Default::default(),
        );
        assert!(compact.compact);
        assert_eq!(compact.active_tiles(), [TileId(inspector.0)]);
        assert_eq!(
            compact
                .workspace
                .tiled()
                .tiles()
                .iter()
                .map(|t| t.id)
                .collect::<std::collections::HashSet<_>>(),
            std::collections::HashSet::from([
                TileId(0),
                TileId(reader.0),
                TileId(left.0),
                TileId(inspector.0)
            ]),
            "Read-first starts with a covered Map; without the rail all tabs remain reachable"
        );
        let switched = compact.with_rail(&frame, true);
        assert_eq!(
            switched
                .workspace
                .tiled()
                .tiles()
                .iter()
                .map(|t| t.id)
                .collect::<std::collections::HashSet<_>>(),
            std::collections::HashSet::from([TileId(left.0), TileId(inspector.0)]),
            "one switch per pane, not per visited activity"
        );
        assert_eq!(switched.active_tiles(), [TileId(inspector.0)]);
        let full = StageProjection::measure(
            &frame,
            Some(left),
            None,
            (1800., 900.),
            1.,
            &Default::default(),
        );
        assert!(!full.compact);
        assert_eq!(full.active_tiles(), [TileId(left.0), TileId(inspector.0)]);
        drop(frame);
        let base_map = record.activity(kind::GRAPH, graph, Base).unwrap();
        assert_ne!(base_map, left);
        assert_eq!(
            record.activity(kind::WORKBENCH, graph, Base).unwrap(),
            reader
        );
        assert_eq!(record.layout.split_at(&[]).unwrap(), ratio);
        let mut invalid = saved.clone();
        invalid["layout"]["root"]["Workspace"]["base"] = 999.into();
        assert!(WorkspaceRecord::restore(invalid, graph).is_err());
        let mut old = saved;
        old["layout"]["root"]["Workspace"]
            .as_object_mut()
            .unwrap()
            .remove("base");
        let mut old = WorkspaceRecord::restore(old, graph).unwrap();
        assert_eq!(old.activity(kind::WORKBENCH, graph, Base).unwrap(), reader);
        assert!(old.layout.showing(left));
    }

    #[test]
    fn inspector_keeps_the_last_publisher_when_it_occupies_the_base() {
        let graph = GraphId::new();
        let mut r = WorkspaceRecord::new(kind::GRAPH, graph);
        r.activity(kind::WORKBENCH, graph, Base).unwrap();
        r.activity(kind::INSPECTOR, graph, Base).unwrap();
        assert!(!r.reading_active());
        assert!(r.reading_source());
        let mut r = WorkspaceRecord::restore(serde_json::to_value(r).unwrap(), graph).unwrap();
        assert!(r.reading_source());
        r.activity(kind::GRAPH, graph, Base).unwrap();
        r.activity(kind::INSPECTOR, graph, Base).unwrap();
        assert!(!r.reading_source());
    }

    #[test]
    fn drop_in_tab_edge_or_invalid_target_and_moving_anchor() {
        let graph = GraphId::new();
        let mut r = WorkspaceRecord::new(kind::GRAPH, graph);
        let read = r.activity(kind::WORKBENCH, graph, Base).unwrap();
        let side = r.activity(kind::INSPECTOR, graph, Beside).unwrap();
        assert_eq!(r.layout.drawer_tile(None), None);
        let (stack, index) = r.layout.tab_position(TileId(side.0)).unwrap();
        let placed = r
            .activity(
                kind::ROSTER,
                graph,
                Drop(DropTarget::Stack { stack, index }),
            )
            .unwrap();
        assert!(r.layout.showing(placed));
        assert!(r.layout.showing(read));
        let before = r.clone();
        assert!(
            r.activity(
                kind::TRAIL,
                graph,
                Drop(DropTarget::Edge {
                    tile: TileId(99),
                    edge: Edge::Bottom
                })
            )
            .is_err()
        );
        assert_eq!(before, r);
        r.apply(
            TileEvent::Dragged {
                tile: TileId(0),
                to: DropTarget::Edge {
                    tile: TileId(placed.0),
                    edge: Edge::Top,
                },
            }
            .into(),
        )
        .unwrap();
        assert_eq!(r.layout.outer_workspace().unwrap().base_pane(), Some(read));
        let mut r = WorkspaceRecord::restore(serde_json::to_value(&r).unwrap(), graph).unwrap();
        r.activity(kind::SETTINGS, graph, Base).unwrap();
        assert!(r.layout.showing(PaneId(0)));
        assert!(r.layout.showing(placed));
        assert!(!r.layout.showing(read));
    }
}
