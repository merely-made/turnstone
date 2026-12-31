use super::Shell;
use winit::event::{PointerKind, PointerSource, WindowEvent};

impl Shell {
    pub(super) fn note_pointer(&mut self, slot: u64, event: &WindowEvent) {
        match event {
            WindowEvent::PointerMoved {
                source: PointerSource::Mouse,
                position,
                ..
            } => self.point_at(slot, (position.x as f32, position.y as f32)),
            WindowEvent::PointerLeft {
                kind: PointerKind::Mouse,
                ..
            } if self.pointer_over.is_some_and(|(over, _)| over == slot) => {
                self.pointer_over = None;
                self.pointer_moved = true;
            },
            _ => {},
        }
    }

    pub(super) fn point_at(&mut self, slot: u64, at: (f32, f32)) {
        self.pointer_over = Some((slot, at));
        self.pointer_moved = true;
    }

    pub(super) fn pointer_is_captured(&self) -> bool {
        self.contributed_pointer.is_some()
            || self.pointer_capture.is_some()
            || self.outer_capture.is_some()
            || super::window_input::captured_mouse(&self.content_sessions.pool).is_some()
            || self
                .lens_windows
                .values()
                .any(|lens| lens.pointer_graph.is_some())
    }

    fn pointer_is_dragging(&self) -> bool {
        self.wb_divider_drag.is_some()
            || self.wb_tab_drag.is_some()
            || self.divider_drag.is_some()
            || self.lens_divider_drag.is_some()
    }

    pub(super) fn follow_pointer(&mut self) {
        if !self.pointer_moved || self.pointer_is_captured() || self.pointer_is_dragging() {
            return;
        }
        self.pointer_moved = false;
        let mut windows = vec![(0, (self.width, self.height))];
        windows.extend(
            self.lens_windows
                .values()
                .map(|lens| (lens.ordinal + 1, (lens.width, lens.height))),
        );
        for (slot, size) in windows {
            let at = self
                .pointer_over
                .filter(|(over, _)| *over == slot as u64)
                .map(|(_, at)| at);
            if self.show_pointer(slot, size, at) {
                self.redraw_window(slot);
            }
        }
    }

    fn show_pointer(&mut self, slot: usize, (w, h): (u32, u32), at: Option<(f32, f32)>) -> bool {
        let history_flushed = if slot == 0 && self.app.history_page.open {
            let inside = at.is_some_and(|(x, y)| match self.app.history_page_read_pane() {
                Some(read_pane) => self.surface_plan().iter().any(|s| {
                    s.kind == crate::surface::SurfaceKind::Pane(read_pane)
                        && x >= s.rect.x
                        && x < s.rect.x + s.rect.w
                        && y >= s.rect.y
                        && y < s.rect.y + s.rect.h
                }),
                None => {
                    let area = crate::chrome_view::workspace_area(
                        self.app.shell_chrome_config(),
                        true,
                        w.max(1),
                        h.max(1),
                    );
                    x >= area.x && x < area.x + area.w && y >= area.y && y < area.y + area.h
                },
            });
            self.app.history_page.set_pointer_inside(inside)
        } else {
            false
        };
        let toolbar = self.chrome.point_at(slot, at, w.max(1), h.max(1));
        let panes = self
            .outer_frames
            .borrow_mut()
            .get_mut(&slot)
            .is_some_and(|frame| frame.point_at(at.filter(|_| !toolbar.covers)));
        toolbar.changed || panes || history_flushed
    }

    fn redraw_window(&self, slot: usize) {
        self.native_frames.invalidate();
        let window = if slot == 0 {
            self.window.as_ref()
        } else {
            self.lens_windows
                .values()
                .find(|lens| lens.ordinal + 1 == slot)
                .map(|lens| &lens.window)
        };
        if let Some(window) = window {
            window.request_redraw();
        }
    }
}
