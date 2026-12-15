// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme_id: None,
            theme_mode: ThemeMode::System,
            page_colors: true,
            reader_colors: pandect::ReaderColors::Theme,
            document_palettes: DocumentPalettes::built_in(),
            ui_zoom: 1.1,
            theme_presentation: None,
            theme_typography: Default::default(),
            interface_font_properties: String::new(),
            system_dark: true,
        }
    }
}
