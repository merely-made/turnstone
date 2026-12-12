// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Map's label limit: how many captions the Map shows at once (P5.2).
//! With this many nodes or fewer in view, every one is captioned; with more,
//! the Map's own rule picks which. It is stored as unset while it is the
//! shipped number, so a change to what Turnstone ships reaches a person who
//! never chose.

use super::*;

/// The Map label limit row.
pub(crate) const LIMIT: &str = "chrome.map.label_limit";

/// What Turnstone ships: the number the canvas itself defaults to.
pub(crate) const SHIPPED: u32 = cartography::canvas::Canvas::DEFAULT_LABEL_BUDGET as u32;

/// The numbers the row accepts; zero shows no caption.
pub(crate) const RANGE: (u32, u32) = (0, 500);

/// Whether two settings differ in the Map label limit.
pub(super) fn differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.map_label_limit != b.map_label_limit
}

impl ApplicationSettingsProvider {
    pub(super) fn map_label_specs(&self) -> Vec<SettingSpec> {
        vec![SettingSpec {
            id: LIMIT.into(),
            label: "Labels shown at once (0 = none)".into(),
            scope: SettingScope::Application,
            movement: SettingMovement::LocalOnly,
            mutability: SettingMutability::Live,
            security: SettingSecurity::Ordinary,
            control: SettingControl::Number {
                min: Some(f64::from(RANGE.0)),
                max: Some(f64::from(RANGE.1)),
                step: Some(1.0),
            },
            value: SettingValue::Number(f64::from(
                self.settings.map_label_limit.unwrap_or(SHIPPED),
            )),
        }]
    }

    /// Apply the Map label limit to `candidate`. `None` when `setting_id`
    /// names some other setting.
    pub(super) fn apply_map_labels(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        if setting_id != LIMIT {
            return None;
        }
        let number = match value {
            SettingValue::Number(number)
                if number.is_finite()
                    && (f64::from(RANGE.0)..=f64::from(RANGE.1)).contains(number) =>
            {
                number.round() as u32
            },
            other => {
                return Some(Err(SettingsError::InvalidValue {
                    setting_id: setting_id.into(),
                    message: format!(
                        "expected Number in {}..={}, got {other:?}",
                        RANGE.0, RANGE.1
                    ),
                }));
            },
        };
        candidate.map_label_limit = (number != SHIPPED).then_some(number);
        Some(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(provider: &mut ApplicationSettingsProvider, value: SettingValue) -> Result<(), SettingsError> {
        provider.apply(&SettingsRef(APPLICATION_REFERENCE.into()), LIMIT, value)
    }

    #[test]
    fn the_stored_limit_reaches_the_shell_chrome_and_unset_takes_the_shipped_number() {
        use crate::settings_pane::ChromeSettings;
        let mut chrome = crate::shell_services::ShellChromeConfig::default();
        assert_eq!(chrome.map_label_limit, 40);
        let chosen = ApplicationSettings { map_label_limit: Some(0), ..Default::default() };
        ChromeSettings::from(&chosen).apply_to(&mut chrome);
        assert_eq!(chrome.map_label_limit, 0);
        ChromeSettings::from(&ApplicationSettings::default()).apply_to(&mut chrome);
        assert_eq!(chrome.map_label_limit, 40);
    }

    #[test]
    fn the_limit_row_describes_the_shipped_number_and_stores_a_bounded_choice() {
        let root = tempfile::tempdir().unwrap();
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        let shown = |provider: &ApplicationSettingsProvider| {
            provider
                .describe(&SettingsRef(APPLICATION_REFERENCE.into()))
                .unwrap()
                .into_iter()
                .find(|spec| spec.id == LIMIT)
                .map(|spec| spec.value)
        };
        assert_eq!(shown(&provider), Some(SettingValue::Number(40.0)));

        apply(&mut provider, SettingValue::Number(15.0)).unwrap();
        assert_eq!(ApplicationSettingsProvider::load(root.path()).unwrap().settings().map_label_limit, Some(15));
        assert_eq!(shown(&provider), Some(SettingValue::Number(15.0)));

        apply(&mut provider, SettingValue::Number(0.0)).unwrap();
        assert_eq!(provider.settings().map_label_limit, Some(0), "zero is a choice");

        assert!(apply(&mut provider, SettingValue::Number(501.0)).is_err());
        assert!(apply(&mut provider, SettingValue::Number(-1.0)).is_err());
        assert!(apply(&mut provider, SettingValue::Number(f64::NAN)).is_err());
        assert!(apply(&mut provider, SettingValue::Text("many".into())).is_err());

        apply(&mut provider, SettingValue::Number(40.0)).unwrap();
        assert_eq!(provider.settings().map_label_limit, None, "the shipped number is stored unset");
    }
}