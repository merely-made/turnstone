// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer's dock rule in the window frame (synthesis D34). Each
//! frame, on the transient workspace clone, a docked drawer is held to its set
//! width and a drawer too wide to dock becomes an overlay. The saved tree is
//! never written.

use super::*;
use crate::panes::{
    DrawerFrame, DrawerSettings, DrawerState, dock_shares, drag_drawer_width, drawer_dividers,
    drawer_far_edge, drawer_presentation, drawer_state_in, nudge_drawer_width,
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

    /// While a drag of the drawer's divider is down, the width it has so far;
    /// `None` returns the frame to the saved setting.
    pub(crate) fn set_drawer_drag(&mut self, width: Option<f32>) {
        if self.drawer_drag != width {
            self.drawer_drag = width;
            self.controls.invalidate();
        }
    }

    /// Which side of the divider at (`path`, `index`) the drawer is on, when
    /// that divider borders the docked drawer: a press on it drags the Drawer
    /// width.
    pub(crate) fn drawer_divider_side(
        &self,
        path: &workbench::TilePath,
        index: usize,
    ) -> Option<bool> {
        self.controls
            .drawer_divider_at(path, index)
            .map(|divider| divider.drawer_after)
    }

    fn drawer_room(&self) -> (f32, f32) {
        let area = self
            .workspace_area
            .unwrap_or(Rect::full(self.size.0, self.size.1));
        (area.w / self.scale, self.drawer.stage_floor)
    }

    /// The Drawer width a pointer at `pointer` (physical pixels along the
    /// split's row) asks for, from the divider hit a press reported: the
    /// split's `area`, `shares` and `gaps`, the divider's `index` and the
    /// drawer's side. Clamped to the range and to the Stage floor.
    pub(crate) fn drawer_width_at(
        &self,
        pointer: f32,
        area: Rect,
        shares: &[f32],
        gaps: &[f32],
        index: usize,
        drawer_after: bool,
    ) -> u32 {
        let (available, floor) = self.drawer_room();
        let far = drawer_far_edge(area.x, area.w, shares, gaps, index, drawer_after);
        let gap = gaps.get(index).copied().unwrap_or(0.0);
        drag_drawer_width(pointer, far, drawer_after, gap, self.scale, available, floor).round()
            as u32
    }

    /// The Drawer width a key or an accessibility step asked for, if it moved
    /// it. The shell saves it through the Settings path.
    pub(crate) fn take_drawer_width_request(&mut self) -> Option<u32> {
        let wider = self.controls.take_drawer_nudge()?;
        let (available, floor) = self.drawer_room();
        let next = nudge_drawer_width(self.drawer.width, wider, available, floor).round();
        (next != self.drawer.width).then_some(next as u32)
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
            frame
                .panes
                .get(&id.0)
                .is_some_and(|(content, _)| content.is_drawer_tool())
        };
        let area = self.workspace_area.unwrap_or(Rect::full(size.0, size.1));
        let scale = self.scale;
        let (width, height) = (area.w / scale, area.h / scale);
        let state = drawer_state_in(
            width,
            DrawerSettings {
                width: self.drawer_drag.unwrap_or(self.drawer.width),
                ..self.drawer
            },
        );
        let summons = crate::panes::drawer_summons();
        let summoned = std::mem::replace(&mut self.drawer_summons, summons) != summons;
        if !state.is_docked() && summoned && current.is_some_and(is_drawer) {
            self.controls.set_overlay_open(true);
        }
        let present = |overlay_open: bool| {
            drawer_presentation(
                workspace.tiled(),
                &is_drawer,
                state,
                DrawerFrame {
                    area: (width, height),
                    divider: 1.0,
                    overlay_open,
                    overlay_rail: 0.0,
                },
            )
        };
        let mut presentation = present(self.controls.overlay_open());
        let anchor = presentation.stacks.first().map(|stack| stack.anchor);
        // The bar's Drawer button shows or hides the overlay (D54). The stack
        // keeps its active tab while hidden, so a reopen is at the last tab.
        // A frame with no drawer leaves it for one that has; a docked one has
        // no overlay to show, so the request ends there.
        if anchor.is_some()
            && let Some(open) = crate::panes::take_drawer_overlay_request()
            && !state.is_docked()
        {
            self.controls.set_overlay_open(open);
            presentation = present(open);
        }
        let tiles = anchor.map_or_else(Vec::new, |id| stack_tiles(workspace.tiled(), id));
        self.overlay_panel = None;
        match state {
            DrawerState::Docked { .. } => {
                self.controls.set_overlay_open(false);
                dock_shares(workspace.tiled_mut(), &presentation);
                let dividers = drawer_dividers(workspace.tiled(), &presentation);
                presentation = Default::default();
                self.controls.set_drawer(presentation, tiles, dividers, true);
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
                let dividers = drawer_dividers(workspace.tiled(), &presentation);
                self.controls
                    .set_drawer(presentation, tiles, dividers, false);
            },
        }
        crate::panes::note_drawer_overlay(
            (!state.is_docked() && anchor.is_some()).then(|| self.controls.overlay_open()),
        );
    }
}
