use super::*;

impl std::fmt::Debug for OmnibarState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OmnibarState")
            .field("open", &self.open)
            .field("mode", &self.mode)
            .field(
                "text",
                &if matches!(self.mode, OmnibarMode::MicronForm(_)) {
                    "[redacted]".to_string()
                } else {
                    self.shown().text().to_owned()
                },
            )
            .field("cursor", &self.input.caret())
            .field("selected", &self.selected)
            .field("suggestions", &self.suggestions)
            .finish()
    }
}
