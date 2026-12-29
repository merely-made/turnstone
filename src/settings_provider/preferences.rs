//! Turnstone overrides three system preferences. Light and dark already have a theme row.
use super::*;
use cambium::preferences::{Preference, PreferenceChoices};

const SHOWN: [Preference; 3] = [
    Preference::Contrast,
    Preference::TextScale,
    Preference::Motion,
];

pub(super) fn appearance_differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.theme != b.theme
        || a.page_colors != b.page_colors
        || a.reader_colors != b.reader_colors
        || a.gpu_map != b.gpu_map
        || a.adaptive_map_detail != b.adaptive_map_detail
        || a.preference_overrides != b.preference_overrides
}

pub(crate) fn choices(settings: &ApplicationSettings) -> PreferenceChoices {
    let mut choices = PreferenceChoices::default();
    for preference in SHOWN {
        let id = preference.setting_id();
        if let Some(value) = settings.preference_overrides.get(id) {
            // An old or unknown value must not disable the other preferences.
            let _ = choices.apply(id, &SettingValue::Text(value.clone()));
        }
    }
    choices
}

pub(super) fn rows(settings: &ApplicationSettings) -> [SettingSpec; 3] {
    let system = cambium_winit::preferences::of_the_system();
    let choices = choices(settings);
    SHOWN.map(|preference| choices.setting(preference, system))
}

pub(super) fn apply(
    settings: &mut ApplicationSettings,
    id: &str,
    value: &SettingValue,
) -> Option<Result<(), SettingsError>> {
    let preference = SHOWN.into_iter().find(|p| p.setting_id() == id)?;
    let spec = choices(settings).setting(preference, Default::default());
    let SettingControl::Choice { options } = spec.control else {
        unreachable!("each preference is a choice")
    };
    if let SettingValue::Text(word) = value
        && options.iter().any(|option| option.value == *word)
    {
        if word == "system" {
            settings.preference_overrides.remove(id);
        } else {
            settings
                .preference_overrides
                .insert(id.into(), word.clone());
        }
        return Some(Ok(()));
    }
    Some(Err(SettingsError::InvalidValue {
        setting_id: id.into(),
        message: format!("expected a choice offered by {}", spec.label),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_local_and_reject_invalid_values_without_changing_the_file() {
        let root = tempfile::tempdir().unwrap();
        let mut provider = ApplicationSettingsProvider::load(root.path()).unwrap();
        let reference = SettingsRef(APPLICATION_REFERENCE.into());
        for spec in rows(provider.settings()) {
            assert_eq!(spec.movement, SettingMovement::LocalOnly);
            assert_eq!(spec.value, SettingValue::Text("system".into()));
            assert!(matches!(spec.control, SettingControl::Choice { .. }));
        }
        for (id, value) in [
            ("preferences.motion", "sometimes"),
            ("preferences.text-scale", "NaN"),
            ("preferences.text-scale", "0"),
            ("preferences.contrast", "forced"),
            ("preferences.scheme", "light"),
        ] {
            assert!(
                provider
                    .apply(&reference, id, SettingValue::Text(value.into()))
                    .is_err()
            );
        }
        assert!(!application_settings_path(root.path()).exists());
    }
}
