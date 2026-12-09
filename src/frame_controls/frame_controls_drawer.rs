// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer in the frame: its overlay state and the dividers the
//! dock rule holds fixed.

use super::*;

impl FrameControls {
    /// What the drawer rule gives this frame: the overlay presentation (empty
    /// when docked), the drawer stack's tiles, and the dividers held fixed.
    pub(crate) fn set_drawer(
        &mut self,
        presentation: WorkbenchPresentation,
        tiles: Vec<TileId>,
        locked: Vec<(TilePath, usize)>,
    ) {
        if self.drawer_tiles != tiles || self.locked != locked {
            self.drawer_tiles = tiles;
            self.locked = locked;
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

    /// Whether the frame holds this divider fixed (a docked drawer's edge).
    pub(super) fn divider_locked(&self, control: &Control) -> bool {
        matches!(control, Control::Divider { path, index, .. }
            if self.locked.iter().any(|(at, i)| at == path && i == index))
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
