// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer's dock rule in the window frame (synthesis D34). Each
//! frame, on the transient workspace clone, a docked drawer is held to its set
//! width and a drawer too wide to dock becomes an overlay. The saved tree is
//! never written.

use super::*;
use crate::panes::{
    DrawerFrame, DrawerSettings, DrawerState, dock_shares, drawer_presentation, drawer_state_in,
    locked_drawer_dividers,
};

/// The tiles of the stack that holds `anchor`.
fn stack_tiles(tree: &TileTree, anchor: TileId) -> Vec<TileId> {
    match tree {
        TileTree::Stack(stack) if stack.tabs.iter().any(|tile| tile.id == anchor) => {
            stack.tabs.iter().map(|tile| tile.id).collect()
        },
        TileTree::Stack(_) => Vec::new(),
        TileTree::Split { children, .. } => children
            .iter()
            .map(|branch| stack_tiles(&branch.tree, anchor))
            .find(|tiles| !tiles.is_empty())
            .unwrap_or_default(),
    }
}

impl OuterFrame {
    pub(crate) fn set_drawer_settings(&mut self, settings: DrawerSettings) {
        if self.drawer != settings {
            self.drawer = settings;
            self.controls.invalidate();
        }
    }

    /// Whether the drawer shows over the Stage and is open now.
    #[cfg(test)]
    pub(crate) fn drawer_overlay_open(&self) -> bool {
        self.overlay_panel.is_some()
    }

    /// A press at `(x, y)` outside the open overlay dismisses it. The press is
    /// not consumed. Returns whether it dismissed.
    pub(crate) fn dismiss_overlay_outside(&mut self, x: f32, y: f32) -> bool {
        let Some(panel) = self.overlay_panel else {
            return false;
        };
        if panel.contains(x, y) {
            return false;
        }
        self.controls.set_overlay_open(false);
        true
    }

    /// Hold the frame's transient `workspace` to the drawer rule. `area` is the
    /// workspace area the frame lays out, so the rule sees the width left once
    /// the Rail and any docked shellbar have taken theirs.
    pub(super) fn present_drawer(
        &mut self,
        workspace: &mut Workspace,
        frame: &crate::panes::workspace_bridge::OuterWorkspace,
        current: Option<TileId>,
        size: (u32, u32),
    ) {
        let is_drawer = |id: TileId| {
            frame.panes.get(&id.0).is_some_and(|(content, _)| {
                crate::panes::is_utility_drawer_kind(content.kind_id().as_str())
            })
        };
        let area = self.workspace_area.unwrap_or(Rect::full(size.0, size.1));
        let scale = self.scale;
        let (width, height) = (area.w / scale, area.h / scale);
        let state = drawer_state_in(width, self.drawer);
        let summons = crate::panes::drawer_summons();
        let summoned = std::mem::replace(&mut self.drawer_summons, summons) != summons;
        if !state.is_docked() && summoned && current.is_some_and(is_drawer) {
            self.controls.set_overlay_open(true);
        }
        let mut presentation = drawer_presentation(
            workspace.tiled(),
            &is_drawer,
            state,
            DrawerFrame {
                area: (width, height),
                divider: 1.0,
                overlay_open: self.controls.overlay_open(),
                overlay_rail: 0.0,
            },
        );
        let anchor = presentation.stacks.first().map(|stack| stack.anchor);
        let tiles = anchor.map_or_else(Vec::new, |id| stack_tiles(workspace.tiled(), id));
        self.overlay_panel = None;
        match state {
            DrawerState::Docked { .. } => {
                self.controls.set_overlay_open(false);
                dock_shares(workspace.tiled_mut(), &presentation);
                let locked = locked_drawer_dividers(workspace.tiled(), &presentation);
                presentation = Default::default();
                self.controls.set_drawer(presentation, tiles, locked);
            },
            DrawerState::Overlay { width: drawer } => {
                if anchor.is_none() {
                    self.controls.set_overlay_open(false);
                } else if self.controls.overlay_open() {
                    self.overlay_panel = Some(Rect::new(
                        area.x + area.w - drawer * scale,
                        area.y,
                        drawer * scale,
                        area.h,
                    ));
                }
                let locked = locked_drawer_dividers(workspace.tiled(), &presentation);
                self.controls.set_drawer(presentation, tiles, locked);
            },
        }
    }
}
