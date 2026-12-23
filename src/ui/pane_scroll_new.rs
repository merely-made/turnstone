use super::*;

impl PaneScroll {
    pub fn new() -> Self {
        Self {
            offset: (0.0, 0.0),
            rows: None,
            fade: cambium_winit::ScrollbarFade::new(),
        }
    }

    pub fn nudge(&mut self, dx: f32, dy: f32) {
        self.offset = (self.offset.0 + dx, self.offset.1 + dy);
        self.fade.note((), std::time::Instant::now());
    }

    pub(crate) fn follow_rows(&mut self, rows: Option<(f32, f32)>) {
        self.rows = rows;
    }

    pub(super) fn page_extent(&self, content: (f32, f32), viewport: (u32, u32)) -> (f32, f32) {
        match self.rows {
            Some(_) => (content.0, viewport.1 as f32),
            None => content,
        }
    }

    pub(super) fn bar_extent(
        &self,
        content: (f32, f32),
        viewport: (u32, u32),
        offset: (f32, f32),
    ) -> ((f32, f32), (f32, f32)) {
        match self.rows {
            Some((scrolled, hidden)) => (
                (content.0, viewport.1 as f32 + hidden),
                (offset.0, scrolled),
            ),
            None => (content, offset),
        }
    }

    pub fn offset(&self) -> (f32, f32) {
        self.offset
    }

    pub fn bars_visible(&mut self) -> bool {
        self.fade.any_visible(std::time::Instant::now())
    }

    pub(super) fn alpha(&self) -> f32 {
        self.fade.alpha((), std::time::Instant::now())
    }
}
