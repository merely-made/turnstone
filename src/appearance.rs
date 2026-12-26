use cambium::preferences::AppPreferences;
use std::path::{Path, PathBuf};
use tabard::library::ThemeLibraryStore;
use tabard::theme::{
    choice::ThemeChoice,
    registry::{Mode, THEME_ID_DEFAULT, ThemeRegistry},
};
use tabard::{ResolvedThemeChoice, SystemLook, Theme};

pub(crate) fn choice_of(stored: &pandect::StoredTheme) -> ThemeChoice {
    let mut choice = ThemeChoice::new(
        stored.theme_id.clone(),
        stored.theme_mode.as_deref().and_then(Mode::from_key),
    );
    for (role, stack) in &stored.fonts.0 {
        if let Some(role) = tabard::FontRole::ALL
            .into_iter()
            .find(|candidate| candidate.key() == role)
        {
            let families = stack
                .iter()
                .filter_map(|name| tabard::FontFamily::new(name.clone()).ok())
                .collect();
            choice.fonts.0.insert(role, families);
        }
    }
    choice
}

pub(crate) fn stored_of(choice: &ThemeChoice) -> pandect::StoredTheme {
    let mut stored = pandect::StoredTheme::new(
        choice.theme_id.clone(),
        choice.theme_mode.as_ref().map(Mode::as_key),
    );
    stored.fonts = pandect::FontStacks(
        choice
            .fonts
            .0
            .iter()
            .map(|(role, stack)| {
                (
                    role.key().to_owned(),
                    stack
                        .iter()
                        .map(|family| family.name().to_owned())
                        .collect(),
                )
            })
            .collect(),
    );
    stored
}

/// What the preferences ask of a theme. It is dark where the system doesn't say.
pub(crate) fn look(preferences: AppPreferences) -> SystemLook {
    let mut look = tabard_workshop::system_look(preferences.now());
    look.dark.get_or_insert(true);
    look
}

/// The choice without its gaps: the default theme, and the system's light or dark.
fn filled_in(choice: &ThemeChoice, look: SystemLook) -> ThemeChoice {
    let mut choice = match choice.theme_id.is_empty() {
        true => ThemeChoice::new(THEME_ID_DEFAULT, choice.theme_mode.clone()),
        false => choice.clone(),
    };
    if choice.theme_mode.is_none() {
        choice.theme_mode = look.dark.map(|dark| Mode::from_flags(dark, false));
    }
    choice
}

/// A theme that was resolved before, for a system that looks like this now.
pub(crate) fn resolve_again(
    resolved: &ResolvedThemeChoice,
    look: SystemLook,
) -> Result<ResolvedThemeChoice, String> {
    let theme: Theme = resolved.theme.clone();
    let requested = resolved.requested.clone();
    let resolved = tabard::resolve_theme_in(theme, &filled_in(&requested, look), look);
    let resolved = resolved.map_err(|error| error.to_string())?;
    Ok(ResolvedThemeChoice {
        requested,
        ..resolved
    })
}

#[derive(Clone, PartialEq)]
pub(crate) struct ThemeCatalog {
    pub path: PathBuf,
    pub registry: ThemeRegistry,
    pub error: Option<String>,
}

pub(crate) fn library_path(data_root: &Path) -> PathBuf {
    std::env::var_os("TURNSTONE_THEME_LIBRARY")
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|dir| dir.join("mere/tabard/themes.json")))
        .unwrap_or_else(|| data_root.join("themes.json"))
}

impl ThemeCatalog {
    pub fn load(path: PathBuf) -> Self {
        let mut registry = ThemeRegistry::default();
        let result = ThemeLibraryStore::load(&path).and_then(|store| {
            for theme in store.themes() {
                registry
                    .add_user_theme(theme.clone())
                    .map_err(std::io::Error::other)?;
            }
            Ok(())
        });
        let error = result.err().map(|error| {
            format!("Could not load theme library: {error}. Existing library is preserved.")
        });
        Self {
            path,
            registry,
            error,
        }
    }

    pub fn resolve(&self, choice: &ThemeChoice) -> Result<ResolvedThemeChoice, String> {
        self.resolve_in(choice, SystemLook::default())
    }

    pub fn resolve_in(
        &self,
        choice: &ThemeChoice,
        look: SystemLook,
    ) -> Result<ResolvedThemeChoice, String> {
        let filled_in = filled_in(choice, look);
        let mut resolved = tabard::resolve_theme_choice_in(&self.registry, &filled_in, look)
            .map_err(|error| error.to_string())?;
        resolved.requested = choice.clone();
        Ok(resolved)
    }

    pub fn modes(&self, choice: Option<&ThemeChoice>) -> Vec<Mode> {
        let mut modes = vec![Mode::Light, Mode::Dark, Mode::HcLight, Mode::HcDark];
        let id = choice
            .map(|choice| choice.theme_id.as_str())
            .filter(|id| !id.is_empty())
            .unwrap_or(THEME_ID_DEFAULT);
        if let Some(theme) = self.registry.theme_def(id) {
            modes.extend(
                theme
                    .mode_sheets
                    .keys()
                    .filter_map(|key| Mode::from_key(key))
                    .filter(|mode| matches!(mode, Mode::Custom(_))),
            );
        }
        modes
    }

    pub fn notice(&self, choice: Option<&ThemeChoice>) -> String {
        let mut notices = self.error.iter().cloned().collect::<Vec<_>>();
        if let Some(choice) = choice {
            match self.resolve(choice) {
                Ok(resolved) => {
                    notices.extend(resolved.diagnostics.iter().map(ToString::to_string));
                    if resolved
                        .theme
                        .typography
                        .0
                        .contains_key(&tabard::FontRole::Interface)
                    {
                        let mut fonts = tabard::Typography::default();
                        fonts.0.insert(
                            tabard::FontRole::Interface,
                            resolved.theme.typography.0[&tabard::FontRole::Interface].clone(),
                        );
                        notices.extend(fonts.missing_families(installed_families()));
                    }
                    for role in interface_preferences(&choice.fonts)
                        .resolve(installed_families(), &font_defaults())
                    {
                        if role.used_default {
                            notices.push(format!(
                                "Interface: requested families are unavailable; using {}.",
                                role.family.name()
                            ));
                        }
                    }
                },
                Err(error) => notices.push(error),
            }
        }
        notices.join(" ")
    }

    pub(crate) fn interface_font_properties(&self, fonts: &tabard::FontPreferences) -> String {
        let fonts = interface_preferences(fonts);
        if fonts.is_empty() {
            return String::new();
        }
        crate::frame_style::interface_font_properties(&fonts, installed_families())
    }
}

fn installed_families() -> &'static [String] {
    static FAMILIES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    FAMILIES.get_or_init(cambium_genet_winit_host::installed_font_families)
}
fn font_defaults() -> std::collections::BTreeMap<tabard::FontRole, tabard::FontFamily> {
    [(
        tabard::FontRole::Interface,
        tabard::FontFamily::new("sans-serif").unwrap(),
    )]
    .into()
}
fn interface_preferences(fonts: &tabard::FontPreferences) -> tabard::FontPreferences {
    tabard::FontPreferences(
        fonts
            .0
            .iter()
            .filter(|(role, _)| **role == tabard::FontRole::Interface)
            .map(|(&role, families)| (role, families.clone()))
            .collect(),
    )
}
