// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::shell_services::AppearanceConfig;
use genet_documents::LiveryDocumentSession;
use genet_livery::{Color, ColorScheme, NormalScheme, PageColors, PageDefaults};
use mere_document_lanes::{
    ReaderDocumentSession, SmolwebDocumentSession, SmolwebPalette, SmolwebTheme,
};
use tabard::theme::registry::Srgb;

pub(in crate::shell) struct PlacementColors {
    pages: Option<PageDefaults>,
    reader: SmolwebTheme,
    text: SmolwebTheme,
}

fn page_colors(pair: tabard::PaperInk) -> PageColors {
    let color = |c: Srgb| Color::srgb8(c.r, c.g, c.b, f32::from(c.a) / 255.0);
    PageColors {
        paper: color(pair.paper),
        ink: color(pair.ink),
    }
}

impl Default for PlacementColors {
    fn default() -> Self {
        Self::new(&AppearanceConfig::default())
    }
}

impl PlacementColors {
    pub(super) fn default_shared() -> Arc<Self> {
        static DEFAULT: std::sync::LazyLock<Arc<PlacementColors>> =
            std::sync::LazyLock::new(Arc::default);
        DEFAULT.clone()
    }

    pub(in crate::shell) fn for_appearance(appearance: &AppearanceConfig) -> Arc<Self> {
        Arc::new(Self::new(appearance))
    }

    fn new(appearance: &AppearanceConfig) -> Self {
        let palettes = &appearance.document_palettes;
        let pages = appearance.page_colors.then(|| PageDefaults {
            light: page_colors(palettes.light.paper_ink()),
            dark: page_colors(palettes.dark.paper_ink()),
        });
        let active = if appearance.tabard_mode().dark() {
            &palettes.dark
        } else {
            &palettes.light
        };
        let tabard::smolweb::SmolwebPalette {
            bg,
            fg,
            link,
            quote,
            pre_bg,
        } = active.reader_palette();
        let app = SmolwebTheme::App(SmolwebPalette {
            bg,
            fg,
            link,
            quote,
            pre_bg,
        });
        let reader = match appearance.reader_colors {
            pandect::ReaderColors::Theme => app.clone(),
            pandect::ReaderColors::Warm => SmolwebTheme::System,
        };
        let text = if appearance.page_colors {
            app
        } else {
            // Plain's foreground is charcoal. Page colours off means actual black.
            let mut plain = SmolwebPalette::for_theme(&SmolwebTheme::Plain, "");
            plain.fg = "#000000".into();
            SmolwebTheme::App(plain)
        };
        Self {
            pages,
            reader,
            text,
        }
    }
}

impl HostPlacement {
    fn preferred_scheme(&self) -> ColorScheme {
        if self.color_mode.dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        }
    }
}

// A response MIME can select the text engine even for a capsule. Only standalone
// text uses the page switch; protocol documents retain their existing theme.
fn standalone_text(engine: &str, address: &str) -> bool {
    engine == inker::routing::ENGINE_NEMATIC_TEXT
        && address.split_once(':').is_some_and(|(scheme, _)| {
            ["file", "http", "https", "data"]
                .iter()
                .any(|s| scheme.eq_ignore_ascii_case(s))
        })
}

impl NodeDocuments {
    pub(super) fn sync_appearance(&mut self, key: &ContentKey, host: &HostPlacement) {
        let Some(controller) = self.pool.content(key).and_then(PeltContent::document) else {
            return;
        };
        let session = controller.session().as_any_ref();
        let colors = &host.colors;
        let prefs = lanes_preferences(host.reading_preferences);
        let text = standalone_text(controller.engine_id(), &controller.request().address);
        let stale = if let Some(page) = session.downcast_ref::<LiveryDocumentSession>() {
            page.normal_scheme() != NormalScheme::Light
                || page.preferred_color_scheme() != host.preferred_scheme()
                || page.page_defaults() != colors.pages
        } else if let Some(reader) = session.downcast_ref::<ReaderDocumentSession>() {
            reader.reading_preferences() != prefs
                || reader.color_mode() != host.color_mode
                || reader.theme().is_some_and(|theme| theme != &colors.reader)
        } else if let Some(portable) = session.downcast_ref::<SmolwebDocumentSession>() {
            let doc = portable.document();
            doc.reading_preferences() != prefs
                || doc.color_mode() != host.color_mode
                || (text && doc.theme().is_some_and(|theme| theme != &colors.text))
        } else {
            false
        };
        // Both mutable borrows retire Pelt caches, even for an idempotent setter.
        if !stale {
            return;
        }
        let Some(controller) = self
            .pool
            .content_mut(key)
            .and_then(PeltContent::document_mut)
        else {
            return;
        };
        let session = controller.session_mut().as_any();
        if let Some(page) = session.downcast_mut::<LiveryDocumentSession>() {
            page.set_normal_scheme(NormalScheme::Light);
            page.set_preferred_color_scheme(host.preferred_scheme());
            page.set_page_defaults(colors.pages);
        } else if let Some(reader) = session.downcast_mut::<ReaderDocumentSession>() {
            let _ = reader.set_reading_preferences(prefs);
            reader.set_color_mode(host.color_mode);
            reader.set_theme(colors.reader.clone());
        } else if let Some(portable) = session.downcast_mut::<SmolwebDocumentSession>() {
            let doc = portable.document_mut();
            let _ = doc.set_reading_preferences(prefs);
            doc.set_color_mode(host.color_mode);
            if text {
                doc.set_theme(colors.text.clone());
            }
        }
    }
}
