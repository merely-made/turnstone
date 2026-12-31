use super::*;

impl ApplicationSettingsProvider {
    pub(super) fn theme_specs(&self) -> Vec<SettingSpec> {
        let mut themes = vec![SettingOption {
            value: String::new(),
            label: "Turnstone default".into(),
        }];
        themes.extend(
            self.theme_catalog
                .registry
                .list()
                .into_iter()
                .map(|theme| SettingOption {
                    value: theme.id.clone(),
                    label: theme.name.clone(),
                }),
        );
        if let Some(choice) = &self.settings.theme
            && !choice.theme_id.is_empty()
            && self
                .theme_catalog
                .registry
                .theme_def(&choice.theme_id)
                .is_none()
        {
            themes.push(SettingOption {
                value: choice.theme_id.clone(),
                label: format!("{} (unavailable)", choice.theme_id),
            });
        }
        let theme = self.settings.theme.as_ref().map(crate::appearance::choice_of);
        let mut modes = vec![SettingOption {
            value: "system".into(),
            label: "Theme default / system".into(),
        }];
        modes.extend(
            self.theme_catalog
                .modes(theme.as_ref())
                .into_iter()
                .map(|mode| SettingOption {
                    value: mode.as_key(),
                    label: mode.label(),
                }),
        );
        if let Some(mode) = theme.as_ref().and_then(|choice| choice.theme_mode.as_ref())
            && !modes.iter().any(|option| option.value == mode.as_key())
        {
            modes.push(SettingOption {
                value: mode.as_key(),
                label: format!("{} (unavailable)", mode.label()),
            });
        }
        vec![
            SettingSpec {
                id: "theme.id".into(),
                label: "Theme".into(),
                scope: SettingScope::Application,
                movement: SettingMovement::PersonaSynced,
                mutability: SettingMutability::Live,
                security: SettingSecurity::Ordinary,
                control: SettingControl::Choice { options: themes },
                value: SettingValue::Text(
                    self.settings
                        .theme
                        .as_ref()
                        .map(|choice| choice.theme_id.clone())
                        .unwrap_or_default(),
                ),
            },
            SettingSpec {
                id: "theme.mode".into(),
                label: "Theme mode".into(),
                scope: SettingScope::Application,
                movement: SettingMovement::PersonaSynced,
                mutability: SettingMutability::Live,
                security: SettingSecurity::Ordinary,
                control: SettingControl::Choice { options: modes },
                value: SettingValue::Text(
                    theme
                        .as_ref()
                        .and_then(|choice| choice.theme_mode.as_ref())
                        .map(Mode::as_key)
                        .unwrap_or_else(|| "system".into()),
                ),
            },
        ]
    }
}
