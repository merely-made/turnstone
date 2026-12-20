use super::*;

impl PaneScroll {
    pub fn new() -> Self {
        Self {
            offset: (0.0, 0.0),
            fade: cambium_winit::ScrollbarFade::new(),
        }
    }

    pub fn nudge(&mut self, dx: f32, dy: f32) {
        self.offset = (self.offset.0 + dx, self.offset.1 + dy);
        self.fade.note((), std::time::Instant::now());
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
