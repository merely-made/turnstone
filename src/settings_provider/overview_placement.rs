// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Where a newly opened Overview goes: the Utility Drawer, or the Stage
//! (synthesis D53). The drawer is the shipped choice and is stored as unset,
//! so a change to what Turnstone ships reaches a person who never chose.

use super::*;

/// The Overview placement row.
pub(crate) const OPENS_IN: &str = "chrome.overview.opens_in";

const DRAWER: &str = "drawer";
const STAGE: &str = "stage";
const OPTIONS: [(&str, &str); 2] = [(DRAWER, "Drawer"), (STAGE, "Stage")];

/// Whether two settings differ in the Overview placement.
pub(super) fn differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.overview_on_stage != b.overview_on_stage
}

impl ApplicationSettingsProvider {
    pub(super) fn overview_placement_specs(&self) -> Vec<SettingSpec> {
        vec![Self::application_choice_spec(
            OPENS_IN,
            "Overview opens in",
            if self.settings.overview_on_stage { STAGE } else { DRAWER },
            &OPTIONS,
            SettingMovement::LocalOnly,
        )]
    }

    /// Apply the Overview placement to `candidate`. `None` when `setting_id`
    /// names some other setting.
    pub(super) fn apply_overview_placement(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        if setting_id != OPENS_IN {
            return None;
        }
        let SettingValue::Text(value) = value else {
            return Some(Err(SettingsError::InvalidValue {
                setting_id: setting_id.into(),
                message: format!("expected Text, got {value:?}"),
            }));
        };
        Some(match value.as_str() {
            DRAWER => {
                candidate.overview_on_stage = false;
                Ok(())
            },
            STAGE => {
                candidate.overview_on_stage = true;
                Ok(())
            },
            other => Err(invalid_choice(setting_id, other, &OPTIONS)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(
        provider: &mut ApplicationSettingsProvider,
        value: SettingValue,
    ) -> Result<(), SettingsError> {
        provider.apply(&SettingsRef(APPLICATION_REFERENCE.into()), OPENS_IN, value)
    }

    fn shown(provider: &ApplicationSettingsProvider) -> Option<SettingValue> {
        provider
            .describe(&SettingsRef(APPLICATION_REFERENCE.into()))
            .unwrap()
            .into_iter()
            .find(|spec| spec.id == OPENS_IN)
            .map(|spec| spec.value)
    }

    #[test]
    fn the_stored_choice_reaches_the_shell_chrome_and_unset_means_the_drawer() {
        use crate::settings_pane::ChromeSettings;
        let mut chrome = crate::shell_services::ShellChromeConfig::default();
        assert!(!chrome.overview_on_stage, "the drawer is the shipped choice");
        let chosen = ApplicationSettings { overview_on_stage: true, ..Default::default() };
        ChromeSettings::from(&chosen).apply_to(&mut chrome);
        assert!(chrome.overview_on_stage);
        ChromeSettings::from(&ApplicationSettings::default()).apply_to(&mut chrome);
        assert!(!chrome.overview_on_stage);
    }

    #[test]
    fn the_row_shows_the_choice_and_the_drawer_is_stored_as_unset() {
        let root = tempfile::tempdir().unwrap();
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        assert_eq!(shown(&provider), Some(SettingValue::Text("drawer".into())));
        let spec = provider
            .describe(&SettingsRef(APPLICATION_REFERENCE.into()))
            .unwrap()
            .into_iter()
            .find(|spec| spec.id == OPENS_IN)
            .unwrap();
        assert_eq!(spec.label, "Overview opens in");
        let SettingControl::Choice { options } = &spec.control else {
            panic!("a two-value choice");
        };
        let labels: Vec<_> = options.iter().map(|option| option.label.as_str()).collect();
        assert_eq!(labels, ["Drawer", "Stage"]);

        apply(&mut provider, SettingValue::Text("stage".into())).unwrap();
        assert!(provider.settings().overview_on_stage);
        assert!(ApplicationSettingsProvider::load(root.path()).unwrap().settings().overview_on_stage);
        assert_eq!(shown(&provider), Some(SettingValue::Text("stage".into())));

        assert!(apply(&mut provider, SettingValue::Text("elsewhere".into())).is_err());
        assert!(apply(&mut provider, SettingValue::Number(1.0)).is_err());

        apply(&mut provider, SettingValue::Text("drawer".into())).unwrap();
        assert!(!provider.settings().overview_on_stage, "the drawer is stored as unset");
        let file = std::fs::read_to_string(pandect::application_settings_path(root.path())).unwrap();
        assert!(!file.contains("overview_on_stage"));
    }
}
