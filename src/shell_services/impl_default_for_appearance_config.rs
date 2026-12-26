use super::*;

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme_id: None,
            theme_mode: ThemeMode::System,
            page_colors: true,
            reader_colors: pandect::ReaderColors::Theme,
            gpu_map: true,
            document_palettes: DocumentPalettes::built_in(),
            ui_zoom: 1.1,
            theme_presentation: None,
            theme_typography: Default::default(),
            interface_font_properties: String::new(),
            preferences: Default::default(),
        }
    }
}
