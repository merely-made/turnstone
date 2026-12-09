// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer in the frame: its overlay state and its dividers. Docked,
//! a drawer divider sets the Drawer width and writes no shares (D41); folded
//! into an overlay, its sliver of a divider is held fixed.

use super::*;

impl FrameControls {
    /// What the drawer rule gives this frame: the overlay presentation (empty
    /// when docked), the drawer stack's tiles, the dividers that border the
    /// drawer, and whether it is docked.
    pub(crate) fn set_drawer(
        &mut self,
        presentation: WorkbenchPresentation,
        tiles: Vec<TileId>,
        dividers: Vec<crate::panes::DrawerDivider>,
        docked: bool,
    ) {
        if self.drawer_tiles != tiles
            || self.drawer_dividers != dividers
            || self.drawer_docked != docked
        {
            self.drawer_tiles = tiles;
            self.drawer_dividers = dividers;
            self.drawer_docked = docked;
            self.invalidate();
        }
        if self.runner.state().presentation != presentation {
            self.invalidate();
            self.runner.update(|s| s.presentation = presentation);
        }
    }

    pub(crate) fn overlay_open(&self) -> bool {
        self.overlay_open
    }

    pub(crate) fn set_overlay_open(&mut self, open: bool) {
        if self.overlay_open != open {
            self.overlay_open = open;
            self.invalidate();
        }
    }

    /// The drawer divider `control` is, while the drawer is docked: dragging
    /// it sets the Drawer width.
    pub(crate) fn drawer_divider(&self, control: &Control) -> Option<&crate::panes::DrawerDivider> {
        let Control::Divider { path, index, .. } = control else {
            return None;
        };
        self.drawer_divider_at(path, *index)
    }

    pub(crate) fn drawer_divider_at(
        &self,
        path: &TilePath,
        index: usize,
    ) -> Option<&crate::panes::DrawerDivider> {
        self.drawer_docked
            .then(|| {
                self.drawer_dividers
                    .iter()
                    .find(|d| d.path == *path && d.index == index)
            })
            .flatten()
    }

    /// Whether the frame holds this divider fixed: the sliver a folded drawer
    /// leaves beside the Stage.
    pub(super) fn divider_locked(&self, control: &Control) -> bool {
        !self.drawer_docked
            && matches!(control, Control::Divider { path, index, .. }
                if self.drawer_dividers.iter().any(|d| d.path == *path && d.index == *index))
    }

    /// A key or an accessibility step on a drawer divider. `delta` is the
    /// fraction step a divider takes (positive moves it right or down); a
    /// drawer divider turns it into the Drawer width's own step, 10 layout
    /// pixels for a fine step, 100 for a coarse one, the bound for Home or
    /// End. Returns whether `control` was a drawer divider.
    pub(crate) fn nudge_drawer(&mut self, control: &Control, delta: f32) -> bool {
        let Some(divider) = self.drawer_divider(control) else {
            return false;
        };
        let wider = if divider.drawer_after { -delta } else { delta };
        self.drawer_nudge = Some(if wider.abs() >= 1.0 {
            f32::INFINITY.copysign(wider)
        } else {
            (wider * 1000.0).round()
        });
        true
    }

    pub(crate) fn take_drawer_nudge(&mut self) -> Option<f32> {
        self.drawer_nudge.take()
    }

    /// Whether `control` belongs to the drawer's own tabs or close button.
    pub(super) fn in_drawer(&self, control: &Control) -> bool {
        match control {
            Control::Tab(id) | Control::Close(id) => self.drawer_tiles.contains(id),
            Control::DrawerClose => true,
            _ => false,
        }
    }

    /// Apply what the presentation reported since the last call: the close
    /// button, the dismiss layer and Escape inside the panel all arrive here.
    pub(super) fn take_presentation_events(&mut self) {
        let mut taken = Vec::new();
        self.runner
            .update(|s| taken = std::mem::take(&mut s.presented));
        for event in taken {
            self.set_overlay_open(matches!(event, PresentationEvent::Opened(_)));
        }
    }
}
