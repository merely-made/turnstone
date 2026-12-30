use super::{
    FrisketLayout, GraphId, PaneContent, PaneId, PaneKindId, PaneNode, event_pane, kind,
    legacy_pane_content,
};
use serde::{Deserialize, Serialize};
use workbench::{TileEvent, TileId, WorkspaceEvent};

pub(super) const VERSION: u32 = 2;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorkspaceRecord {
    version: u32,
    pub layout: FrisketLayout,
    pub current: PaneId,
    next: u64,
    primary: Option<PaneId>,
}

impl WorkspaceRecord {
    pub fn new(root: &str, graph: GraphId) -> Self {
        let layout = FrisketLayout::for_root(root, graph);
        let current = layout.pane_for_kind(root).unwrap_or(PaneId(0));
        let next = current.0 + 1;
        Self {
            version: VERSION,
            layout,
            current,
            next,
            primary: Some(current),
        }
    }

    pub fn capture(
        mut layout: FrisketLayout,
        focus: Option<PaneId>,
        next: Option<u64>,
    ) -> Result<Self, String> {
        layout.adopt_workspace()?;
        let frame = layout.outer_workspace()?;
        let active = frame.active_ids();
        let current = focus
            .filter(|id| active.contains(&TileId(id.0)))
            .or_else(|| active.first().map(|id| PaneId(id.0)))
            .ok_or("The workspace needs a visible pane")?;
        let minimum = frame
            .panes
            .keys()
            .next_back()
            .copied()
            .unwrap_or_default()
            .checked_add(1)
            .ok_or("Pane identity limit reached")?;
        let next = next.unwrap_or(minimum);
        if next < minimum {
            return Err("Workspace would reuse a pane identity".into());
        }
        drop(frame);
        let mut record = Self {
            version: VERSION,
            layout,
            current,
            next,
            primary: None,
        };
        record.focus(current);
        Ok(record)
    }

    // Native captures are snapshots, not a continuous WorkspaceRecord as
    // on web. A follower can have the keys while its publisher is covered.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn with_publisher(mut self, publisher: Option<PaneId>) -> Self {
        if self.primary.is_none()
            && let Some(id) = publisher
            && self.layout.iter_leaves().any(|(key, content, _)| {
                key == id && matches!(content, PaneContent::Orrery | PaneContent::Workbench)
            })
        {
            self.primary = Some(id);
        }
        self
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn publisher(&self) -> Option<PaneId> {
        self.primary
            .or_else(|| self.layout.pane_for_kind(kind::GRAPH))
    }

    pub(super) fn retain_cursor(&mut self, current: &Self) {
        self.next = self.next.max(current.next);
    }

    pub(crate) fn next_identity(&self) -> u64 {
        self.next
    }

    pub(crate) fn decode(value: serde_json::Value) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Saved {
            version: u32,
            layout: FrisketLayout,
            current: Option<PaneId>,
            next: Option<u64>,
            primary: Option<PaneId>,
        }
        let saved: Saved =
            serde_json::from_value(value).map_err(|e| format!("Workspace unreadable: {e}"))?;
        if saved.version != VERSION {
            return Err("Unsupported workspace version".into());
        }
        let mut record = Self::capture(saved.layout, saved.current, saved.next)?;
        if saved.current.is_some_and(|id| id != record.current) {
            return Err("The focused pane is not visible".into());
        }
        if let Some(id) = saved.primary {
            if !record.layout.iter_leaves().any(|(key, content, _)| {
                key == id && matches!(content, PaneContent::Orrery | PaneContent::Workbench)
            }) {
                return Err("The primary pane no longer exists".into());
            }
            record.primary = Some(id);
        }
        Ok(record)
    }

    pub fn restore(value: serde_json::Value, graph: GraphId) -> Result<Self, String> {
        let saved = Self::decode(value)?;
        for (_, content, id) in saved.layout.iter_leaves() {
            if content.follows_active_graph() && id != graph {
                return Err("Pane belongs to another graph".into());
            }
        }
        Ok(saved)
    }

    /// # Errors
    /// Propagates placement errors without transferring focus.
    pub fn activity(
        &mut self,
        role: &str,
        graph: GraphId,
        placement: super::ActivityPlacement,
    ) -> Result<PaneId, String> {
        let pane = self
            .layout
            .place_activity(role, graph, &mut self.next, placement)?;
        self.focus(pane);
        Ok(pane)
    }

    // Named opening changes the base stack and its source, not the saved
    // keyboard focus of a separate split. A live identity is reusable only
    // in the base or when entirely absent from the restored placement.
    pub(super) fn open_base(
        &mut self,
        role: &str,
        graph: GraphId,
        retained: Option<&Self>,
    ) -> Result<(), String> {
        let peer = (!self.layout.in_base(self.current)).then_some(self.current);
        let previous = retained.map(|r| r.layout.outer_workspace()).transpose()?;
        let live = previous.as_ref().and_then(|outer| outer.base_pane());
        let mut cursor = self.next;
        if let Some(id) = live {
            if self.layout.in_base(id) {
                self.layout.activate(id)?;
            } else if !self.layout.outer_workspace()?.panes.contains_key(&id.0) {
                cursor = id.0;
            }
        }
        let pane =
            self.layout
                .place_activity(role, graph, &mut cursor, super::ActivityPlacement::Base)?;
        self.next = self.next.max(cursor);
        if let Some(previous) = previous
            && Some(pane) == live
        {
            let outer = self.layout.workspace_mut().ok_or("Invalid workspace")?;
            if let Some(binding) = previous.panes.get(&pane.0) {
                outer.panes.insert(pane.0, binding.clone());
            }
            if let Some(descriptor) = previous.descriptors.get(&pane.0) {
                outer.descriptors.insert(pane.0, descriptor.clone());
            }
            if let Some(state) = previous.view_states.get(&pane.0) {
                outer.view_states.insert(pane.0, state.clone());
            }
        }
        if let Some(source) = retained.and_then(|r| r.primary)
            && self.layout.iter_leaves().any(|(id, _, _)| id == source)
        {
            self.primary = Some(source);
        }
        self.focus(pane);
        if let Some(peer) = peer {
            self.current = peer;
        }
        Ok(())
    }

    pub fn active(&self, role: &str) -> bool {
        self.layout
            .iter_leaves()
            .any(|(id, content, _)| content.kind_id().as_str() == role && self.layout.showing(id))
    }

    pub fn focused(&self, role: &str) -> bool {
        self.layout
            .iter_leaves()
            .any(|(id, content, _)| id == self.current && content.kind_id().as_str() == role)
    }

    // The publisher survives a switch to a follower such as Inspect. The
    // reader need not be painted for its document to remain the source.
    pub fn reading_source(&self) -> bool {
        self.layout
            .iter_leaves()
            .any(|(id, pane, _)| Some(id) == self.primary && matches!(pane, PaneContent::Workbench))
    }

    pub fn reading_active(&self) -> bool {
        self.active(kind::WORKBENCH)
            && !self.layout.iter_leaves().any(|(id, pane, _)| {
                Some(id) == self.primary
                    && matches!(pane, PaneContent::Orrery)
                    && self.layout.showing(id)
            })
    }

    fn focus(&mut self, id: PaneId) {
        self.current = id;
        if self.focused(kind::GRAPH) || self.focused(kind::WORKBENCH) {
            self.primary = Some(id);
        }
    }

    pub fn show(&mut self, role: &str, graph: GraphId) -> Result<(), String> {
        if let Some(id) = self.layout.pane_for_kind(role) {
            self.layout.activate(id)?;
            self.focus(id);
            return Ok(());
        }
        self.open_role(role, graph)
    }

    fn open_role(&mut self, role: &str, graph: GraphId) -> Result<(), String> {
        let content = legacy_pane_content(&PaneKindId::new(role)).ok_or("Unknown pane kind")?;
        let id = PaneId(self.next);
        let next = self
            .next
            .checked_add(1)
            .ok_or("No pane identity available")?;
        let owner = if content.follows_active_graph() {
            graph
        } else {
            GraphId::nil()
        };
        let placed = if matches!(content, PaneContent::Workbench | PaneContent::Orrery) {
            let other = if role == kind::GRAPH {
                kind::WORKBENCH
            } else {
                kind::GRAPH
            };
            let beside = self.layout.pane_for_kind(other).unwrap_or(self.current);
            self.layout.summon_in_stack(
                beside,
                PaneNode::Leaf {
                    pane_id: id,
                    content,
                    graph_id: owner,
                },
            )
        } else {
            let main = self
                .layout
                .outer_workspace()?
                .base_pane()
                .unwrap_or_else(|| self.main_pane());
            let target = if role == kind::COMMS {
                self.current
            } else {
                main
            };
            self.layout.place_tool(Some(target), id, content, owner)
        };
        if !placed {
            return Err("Unable to place this pane".into());
        }
        self.focus(id);
        self.next = next;
        Ok(())
    }

    fn main_pane(&self) -> PaneId {
        if let Some(id) = self.primary
            && self.layout.showing(id)
        {
            return id;
        }
        [kind::WORKBENCH, kind::GRAPH]
            .into_iter()
            .filter_map(|role| self.layout.pane_for_kind(role))
            .find(|id| self.layout.showing(*id))
            .unwrap_or(self.current)
    }

    pub fn toggle_tool(&mut self, role: &str, graph: GraphId) -> Result<(), String> {
        let Some(id) = self.layout.tool_instance(role) else {
            return self.open_role(role, graph);
        };
        let visible = self.layout.showing(id);
        let main = self
            .layout
            .outer_workspace()?
            .base_pane()
            .unwrap_or_else(|| self.main_pane());
        if main == id {
            return self.show(kind::GRAPH, graph);
        }
        let beside = if role == kind::COMMS && self.current != id {
            self.current
        } else {
            main
        };
        self.layout.toggle_existing(id, main, beside)?;
        let focus = if visible { main } else { id };
        self.layout.activate(focus)?;
        self.focus(focus);
        Ok(())
    }

    pub fn arrange_read(&mut self, graph: GraphId, split: bool) -> Result<(), String> {
        use workbench::{DropTarget, Edge};
        let mut next = self.clone();
        next.show(kind::GRAPH, graph)?;
        let map = TileId(next.current.0);
        next.show(kind::WORKBENCH, graph)?;
        let reading = TileId(next.current.0);
        let to = if split {
            DropTarget::Edge {
                tile: map,
                edge: Edge::Right,
            }
        } else {
            let frame = next.layout.outer_workspace()?;
            let path = super::workspace_bridge::path_for(frame.workspace.tiled(), map)
                .ok_or("Map must be docked to stack the reading pane")?;
            DropTarget::Stack {
                stack: super::workspace_bridge::path_indices(&path),
                index: 1,
            }
        };
        next.apply(TileEvent::Dragged { tile: reading, to }.into())?;
        if next.active(kind::GRAPH) != split || !next.active(kind::WORKBENCH) {
            return Err("Could not place Read with Map".into());
        }
        *self = next;
        Ok(())
    }

    pub fn apply(&mut self, event: WorkspaceEvent) -> Result<(), String> {
        let pane = event_pane(&event);
        if let Some(pane) = pane
            && !self.layout.outer_workspace()?.panes.contains_key(&pane.0)
        {
            return Err("That pane is no longer in this workspace".into());
        }
        if matches!(event, WorkspaceEvent::Tile(TileEvent::Closed(_)))
            && self.layout.iter_leaves().count() <= 1
        {
            return Err("The workspace needs at least one pane".into());
        }
        let previous = self.current;
        let mut layout = self.layout.clone();
        let outcome = layout.apply_workspace(&event)?;
        if outcome.effect().is_some() {
            return Err("This host could not move that pane".into());
        }
        if !outcome.changed() {
            if let WorkspaceEvent::Tile(TileEvent::Activated(id)) = event
                && self.layout.showing(PaneId(id.0))
            {
                self.focus(PaneId(id.0));
            }
            return Ok(());
        }
        let active = layout.outer_workspace()?.active_ids();
        let focus = pane
            .filter(|id| active.contains(&TileId(id.0)))
            .or_else(|| active.contains(&TileId(previous.0)).then_some(previous))
            .or_else(|| active.first().map(|id| PaneId(id.0)))
            .ok_or("The workspace needs a visible pane")?;
        self.layout = layout;
        self.primary = self
            .primary
            .filter(|id| self.layout.iter_leaves().any(|(pane, _, _)| pane == *id));
        self.focus(focus);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reopen(state: &WorkspaceRecord, graph: GraphId) -> WorkspaceRecord {
        WorkspaceRecord::restore(serde_json::to_value(state).unwrap(), graph).unwrap()
    }

    #[test]
    fn split_restacks_and_restores_one_identity_per_view() {
        let graph = GraphId::new();
        let mut state = WorkspaceRecord::new(kind::GRAPH, graph);
        assert_eq!(state.current, PaneId(0));
        state.arrange_read(graph, true).unwrap();
        assert!(state.active(kind::GRAPH));
        assert!(state.active(kind::WORKBENCH));
        let reading = state.current;
        let mut state = reopen(&state, graph);
        state.arrange_read(graph, false).unwrap();
        assert!(!state.active(kind::GRAPH));
        assert!(state.active(kind::WORKBENCH));
        assert_eq!(state.current, reading);
        assert_eq!(state.layout.iter_leaves().count(), 2);
        state.show(kind::GRAPH, graph).unwrap();
        assert_eq!(state.current, PaneId(0));
        assert_eq!(state, reopen(&state, graph));
    }

    #[test]
    fn read_first_and_drawer_restore_without_overwriting_the_forme() {
        let graph = GraphId::new();
        let mut state = WorkspaceRecord::new(kind::WORKBENCH, graph);
        assert!(state.active(kind::WORKBENCH));
        state.toggle_tool(kind::INSPECTOR, graph).unwrap();
        state.toggle_tool(kind::ARRANGE, graph).unwrap();
        assert!(state.active(kind::WORKBENCH));
        assert!(!state.active(kind::INSPECTOR));
        assert!(state.active(kind::ARRANGE));
        assert_eq!(state, reopen(&state, graph));
        state.toggle_tool(kind::INSPECTOR, graph).unwrap();
        assert!(state.active(kind::INSPECTOR));
        state.toggle_tool(kind::INSPECTOR, graph).unwrap();
        assert!(state.active(kind::ARRANGE));
        assert_eq!(state, reopen(&state, graph));
    }

    #[test]
    fn drawer_stays_on_the_right_of_a_split_after_hide_and_reopen() {
        let graph = GraphId::new();
        let mut state = WorkspaceRecord::new(kind::GRAPH, graph);
        state.toggle_tool(kind::ROSTER, graph).unwrap();
        state.toggle_tool(kind::INSPECTOR, graph).unwrap();
        let drawer = state.current;
        for _ in 0..2 {
            let frame = state.layout.outer_workspace().unwrap();
            assert_eq!(frame.active_tiled_ids().last(), Some(&TileId(drawer.0)));
            let workbench::TileTree::Split { children, .. } = frame.workspace.tiled() else {
                panic!("The drawer must be a sibling of the whole stage");
            };
            assert_eq!(children.len(), 2);
            assert_eq!(children[0].tree.tiles().len(), 2);
            assert_eq!(children[1].tree.tiles().len(), 1);
            assert!(state.active(kind::ROSTER));
            assert!(state.active(kind::GRAPH));
            state.toggle_tool(kind::INSPECTOR, graph).unwrap();
            assert!(!state.active(kind::INSPECTOR));
            state.toggle_tool(kind::INSPECTOR, graph).unwrap();
        }
    }

    #[test]
    fn stale_owner_missing_identity_and_last_close_cannot_replace_the_current_view() {
        let graph = GraphId::new();
        let mut state = WorkspaceRecord::new(kind::GRAPH, graph);
        let original = state.clone();
        assert!(state.apply(TileEvent::Closed(TileId(0)).into()).is_err());
        assert!(
            state
                .apply(TileEvent::Activated(TileId(99)).into())
                .is_err()
        );
        assert_eq!(state, original);
        let mut saved = serde_json::to_value(&state).unwrap();
        assert!(WorkspaceRecord::restore(saved.clone(), GraphId::new()).is_err());
        saved["current"] = 123.into();
        assert!(WorkspaceRecord::restore(saved.clone(), graph).is_err());
        saved["current"] = 0.into();
        saved["next"] = 0.into();
        assert!(WorkspaceRecord::restore(saved, graph).is_err());
    }
}
