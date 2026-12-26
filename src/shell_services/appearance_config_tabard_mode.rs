use super::*;

impl AppearanceConfig {
    pub fn tabard_mode(&self) -> tabard::theme::registry::Mode {
        let look = crate::appearance::look(self.preferences);
        let mode = self.theme_mode.tabard(look.dark != Some(false));
        if look.high_contrast {
            mode.with_high_contrast()
        } else {
            mode
        }
    }

    /// The setting of this app times the system's text size.
    pub fn zoom(&self) -> f32 {
        (self.ui_zoom * self.preferences.now().text_scale).clamp(0.5, 3.0)
    }
}
