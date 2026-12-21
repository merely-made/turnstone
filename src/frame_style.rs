use tabard::{FontRole, ThemePresentation, Typography};

const INTERFACE: &str = ".frisket-tab,.frisket-label,.frisket-close";

pub(crate) fn interface_font_properties(
    fonts: &tabard::FontPreferences,
    installed: &[String],
) -> String {
    let fonts = tabard::FontPreferences(
        fonts
            .0
            .iter()
            .filter(|(role, _)| **role == FontRole::Interface)
            .map(|(&role, families)| (role, families.clone()))
            .collect(),
    );
    let defaults = [(
        FontRole::Interface,
        tabard::FontFamily::new("sans-serif").unwrap(),
    )]
    .into();
    fonts.css_custom_properties(installed, &defaults)
}

pub(crate) fn stylesheet(
    presentation: Option<&ThemePresentation>,
    mode: &tabard::theme::registry::Mode,
    typography: &Typography,
    interface_font_properties: &str,
    zoom: f32,
) -> String {
    let zoom = if zoom.is_finite() {
        zoom.clamp(0.5, 3.0)
    } else {
        1.0
    };
    let palette = tabard::presentation_palette(
        presentation.unwrap_or(&ThemePresentation::AuthoredStylesheet(Vec::new())),
        mode,
        tabard::theme::registry::THEME_ID_DEFAULT,
    );
    let mut sheet = format!(
        "{}\n{}\n{}\n{}",
        cambium::FRISKET_CSS,
        cambium::WORKSPACE_CSS,
        palette.css_custom_properties(),
        crate::panes::frame_rules(zoom),
    );
    sheet.push_str("[data-frame-focus=true]{outline:2px solid var(--tabard-color-primary);outline-offset:-2px;}\n");
    sheet.push_str(&typography.css_custom_properties());
    sheet.push_str(&typography.role_css(FontRole::Interface, INTERFACE));
    if !interface_font_properties.is_empty() {
        sheet.push_str(interface_font_properties);
        sheet.push_str(&format!(
            "{INTERFACE}{{font-family:var(--tabard-font-interface);}}\n"
        ));
    }
    if let Some(ThemePresentation::AuthoredStylesheet(rules)) = presentation {
        let generated = typography.css_custom_properties();
        let skip = usize::from(!generated.is_empty() && rules.first() == Some(&generated));
        sheet.push_str(&rules[skip..].join("\n"));
    }
    sheet
}
