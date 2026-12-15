// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use std::sync::{Arc, LazyLock};
use tabard::theme::registry::{Mode, THEME_ID_DEFAULT};
use tabard::{ModePalette, ResolvedThemeChoice, ThemePresentation, presentation_palette};

/// Retain both schemes even under a fixed UI mode: a page can request the other one.
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentPalettes {
    pub light: ModePalette,
    pub dark: ModePalette,
}

impl DocumentPalettes {
    pub(crate) fn built_in() -> Arc<Self> {
        static DEFAULT: LazyLock<Arc<DocumentPalettes>> =
            LazyLock::new(|| Arc::new(DocumentPalettes::resolve(None)));
        DEFAULT.clone()
    }

    pub(crate) fn resolve(choice: Option<&ResolvedThemeChoice>) -> Self {
        let selected = choice.and_then(|c| c.resolved.theme_mode.as_ref());
        let hc = selected.is_some_and(Mode::high_contrast);
        let palette = |mode: Mode| {
            let presentation = choice.and_then(|c| c.theme.presentation_for_mode(&mode).ok());
            presentation_palette(
                presentation
                    .as_ref()
                    .unwrap_or(&ThemePresentation::AuthoredStylesheet(Vec::new())),
                &mode,
                THEME_ID_DEFAULT,
            )
        };
        let dark = match selected {
            Some(custom @ Mode::Custom(_)) => custom.clone(),
            _ => Mode::from_flags(true, hc),
        };
        Self {
            light: palette(Mode::from_flags(false, hc)),
            dark: palette(dark),
        }
    }
}
