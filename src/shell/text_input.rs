// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Shell {
    pub(super) fn accepts_controlled_text(&self) -> bool {
        if self.outer_focus.is_some()
            && !self.app.omnibar.open
            && !self.app.document_find.open
            && self.app.asks.focused().is_none()
        {
            return false;
        }
        if self.app.asks.focused().is_some() {
            return self.app.asks.focused().is_some_and(|ask| ask.accepts_text());
        }
        self.pane_text_in_window(0)
            || self
                .content_sessions
                .hosted_ime_target(self.app.focus, 0)
                .is_some()
            || window_input::document_accepts_ime(&self.content_sessions.pool, self.app.focus, 0)
            || self.app.omnibar.open
            || self.app.document_find.open
            || self.app.asks.focused().is_some_and(|ask| ask.accepts_text())
    }

    pub(super) fn sync_ime_allowed(&self) {
        if let Some(window) = self.window.as_ref() {
            window.set_ime_allowed(self.accepts_controlled_text());
        }
        for lens in self.lens_windows.values() {
            let window = lens.ordinal as u64 + 1;
            let host_editor = self.app.omnibar.open
                || self.app.document_find.open
                || self.app.asks.focused().is_some();
            lens.window.set_ime_allowed(
                !host_editor
                    && (self.pane_text_in_window(window)
                        || self
                            .content_sessions
                            .hosted_ime_target(self.app.focus, window)
                            .is_some()
                        || window_input::document_accepts_ime(
                            &self.content_sessions.pool,
                            self.app.focus,
                            window,
                        )),
            );
        }
    }

    pub(super) fn inline_text_in_window(&self, window: u64) -> bool {
        if frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            window,
            self.app.session_id.as_uuid(),
        ) {
            return false;
        }
        match self.app.focus {
            crate::surface::FocusTarget::Pane(pane) => {
                self.focus_in_window(window, self.app.focus)
                    && self.renderers.inline_accepts_text(pane)
            },
            _ => false,
        }
    }

    pub(super) fn pane_text_in_window(&self, window: u64) -> bool {
        if frame_keys::header_focus_in_window(
            self.outer_focus.as_ref(),
            window,
            self.app.session_id.as_uuid(),
        ) {
            return false;
        }
        let crate::surface::FocusTarget::Pane(pane) = self.app.focus else {
            return false;
        };
        self.focus_in_window(window, self.app.focus)
            && (self.renderers.inline_accepts_text(pane)
                || self
                    .renderers
                    .contributed
                    .get(pane)
                    .is_some_and(|view| view.accepts_text()))
    }

    pub(super) fn document_ime_cursor_area(&mut self, window: u64) -> Option<crate::surface::Rect> {
        if self.app.omnibar.open
            || self.app.document_find.open
            || self.app.asks.focused().is_some()
            || frame_keys::header_focus_in_window(
                self.outer_focus.as_ref(),
                window,
                self.app.session_id.as_uuid(),
            )
        {
            return None;
        }
        self.content_sessions
            .hosted_cursor(self.app.focus, window)
            .or_else(|| {
                window_input::document_text_input_area(
                    &self.content_sessions.pool,
                    self.app.focus,
                    window,
                )
            })
    }

    pub(super) fn pane_ime_cursor_area(&self, window: u64) -> Option<crate::surface::Rect> {
        if !self.pane_text_in_window(window) {
            return None;
        }
        let crate::surface::FocusTarget::Pane(pane) = self.app.focus else {
            return None;
        };
        let plan = if window == 0 {
            self.surface_plan()
        } else {
            let lens = self
                .lens_windows
                .values()
                .find(|lens| lens.ordinal as u64 + 1 == window)?;
            self.lens_plan(lens.ordinal, lens.width, lens.height)
        };
        let surface = plan
            .iter()
            .find(|s| s.kind == crate::surface::SurfaceKind::Pane(pane))?;
        let (x, y, width, height) = self
            .renderers
            .inline_cursor_area(pane)
            .or_else(|| self.renderers.contributed.get(pane)?.ime_cursor_area())?;
        Some(crate::surface::Rect::new(
            surface.rect.x + x,
            surface.rect.y + y,
            width.max(1.0),
            height.max(1.0),
        ))
    }
}
