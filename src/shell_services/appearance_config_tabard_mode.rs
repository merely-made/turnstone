use super::*;

impl AppearanceConfig {
    pub fn tabard_mode(&self) -> tabard::theme::registry::Mode {
        self.theme_mode.tabard(self.system_dark)
    }

    pub fn zoom(&self) -> f32 {
        self.ui_zoom.clamp(0.5, 3.0)
    }
}
