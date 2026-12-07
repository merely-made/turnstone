// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use cambium::{SurfaceEffect, SurfaceViewport};
use mere_view::ViewStatus;

use super::{COMPACT_DETAIL_HEIGHT, DETAIL_HEIGHT, GraphSession, State};

const TOOLBAR_HEIGHT: u32 = 32;
const HISTORY_HEIGHT: u32 = 80;

impl GraphSession {
    pub(super) fn sync_graph_viewport(&mut self, viewport: SurfaceViewport) -> Vec<SurfaceEffect> {
        let state = self.runner.state();
        let content_size = |state: &State| {
            let width = viewport.width.max(1.0) as u32;
            let height = viewport.height.max(1.0) as u32;
            if !matches!(state.model.status, ViewStatus::Ready) {
                return (width, height);
            }
            let controls = if state.coop.is_open() && !state.history.is_pinned() {
                140
            } else {
                0
            };
            let (history, details) = if state.history.is_open() {
                let details = if state.record.is_some() {
                    COMPACT_DETAIL_HEIGHT
                } else {
                    0
                };
                (HISTORY_HEIGHT, details)
            } else {
                (0, DETAIL_HEIGHT)
            };
            (
                width,
                height
                    .saturating_sub(details + TOOLBAR_HEIGHT + controls + history)
                    .max(1),
            )
        };
        let size = content_size(state);
        let changed = state
            .connection
            .as_ref()
            .is_some_and(|connection| !matches!(connection.updates.has_changed(), Ok(false)));
        let coop_changed = state.coop.take_dirty();
        if !changed && !coop_changed && state.size == size {
            return Vec::new();
        }
        self.runner.update(|state| {
            if changed && let Some(connection) = &mut state.connection {
                let update = connection.updates.borrow_and_update().clone();
                state.update_model(update);
            }
            state.coop.sync();
            let size = content_size(state);
            state.size = size;
            state.view.lay_out(&state.model, size.0, size.1);
        });
        self.leaf_dirty = true;
        self.effects()
    }
}
