// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Utility Drawer's two application settings: how wide it docks and the
//! least width the Stage keeps beside it (synthesis D34).

use super::*;
use crate::panes::{DRAWER_WIDTH, DRAWER_WIDTH_RANGE, STAGE_FLOOR, STAGE_FLOOR_RANGE};

/// The Drawer width row. The shell saves a divider drag through it.
pub(crate) const WIDTH: &str = "chrome.drawer.width";
const FLOOR: &str = "chrome.stage.floor";

/// Whether two settings differ in either drawer number.
pub(super) fn differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.drawer_width != b.drawer_width || a.stage_floor != b.stage_floor
}

fn number_spec(id: &str, label: &str, value: u32, (min, max): (u32, u32)) -> SettingSpec {
    SettingSpec {
        id: id.into(),
        label: label.into(),
        scope: SettingScope::Application,
        movement: SettingMovement::LocalOnly,
        mutability: SettingMutability::Live,
        security: SettingSecurity::Ordinary,
        control: SettingControl::Number {
            min: Some(f64::from(min)),
            max: Some(f64::from(max)),
            step: Some(10.0),
        },
        value: SettingValue::Number(f64::from(value)),
    }
}

impl ApplicationSettingsProvider {
    pub(super) fn drawer_specs(&self) -> Vec<SettingSpec> {
        let settings = &self.settings;
        vec![
            number_spec(
                WIDTH,
                "Drawer width",
                settings.drawer_width.unwrap_or(DRAWER_WIDTH),
                DRAWER_WIDTH_RANGE,
            ),
            number_spec(
                FLOOR,
                "Stage floor",
                settings.stage_floor.unwrap_or(STAGE_FLOOR),
                STAGE_FLOOR_RANGE,
            ),
        ]
    }

    /// Apply a drawer setting to `candidate`. `None` when `setting_id` names
    /// some other setting. The shipped number is stored as unset, so a later
    /// change to what Turnstone ships reaches a person who never chose.
    pub(super) fn apply_drawer(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        let (range, shipped) = match setting_id {
            WIDTH => (DRAWER_WIDTH_RANGE, DRAWER_WIDTH),
            FLOOR => (STAGE_FLOOR_RANGE, STAGE_FLOOR),
            _ => return None,
        };
        let number = match value {
            SettingValue::Number(number)
                if number.is_finite()
                    && (f64::from(range.0)..=f64::from(range.1)).contains(number) =>
            {
                number.round() as u32
            },
            other => {
                return Some(Err(SettingsError::InvalidValue {
                    setting_id: setting_id.into(),
                    message: format!(
                        "expected Number in {}..={}, got {other:?}",
                        range.0, range.1
                    ),
                }));
            },
        };
        let stored = (number != shipped).then_some(number);
        if setting_id == WIDTH {
            candidate.drawer_width = stored;
        } else {
            candidate.stage_floor = stored;
        }
        Some(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(
        provider: &mut ApplicationSettingsProvider,
        id: &str,
        value: f64,
    ) -> Result<(), SettingsError> {
        provider.apply(
            &SettingsRef(APPLICATION_REFERENCE.into()),
            id,
            SettingValue::Number(value),
        )
    }

    #[test]
    fn drawer_settings_describe_the_shipped_numbers_and_store_a_bounded_choice() {
        let root = tempfile::tempdir().unwrap();
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        let value = |provider: &ApplicationSettingsProvider, id: &str| {
            provider
                .describe(&SettingsRef(APPLICATION_REFERENCE.into()))
                .unwrap()
                .into_iter()
                .find(|spec| spec.id == id)
                .map(|spec| spec.value)
        };
        assert_eq!(value(&provider, WIDTH), Some(SettingValue::Number(320.0)));
        assert_eq!(value(&provider, FLOOR), Some(SettingValue::Number(580.0)));

        apply(&mut provider, WIDTH, 360.0).unwrap();
        apply(&mut provider, FLOOR, 640.0).unwrap();
        assert!(apply(&mut provider, WIDTH, 199.0).is_err());
        assert!(apply(&mut provider, FLOOR, 319.0).is_err());
        assert!(apply(&mut provider, WIDTH, f64::NAN).is_err());
        assert!(
            provider
                .apply(
                    &SettingsRef(APPLICATION_REFERENCE.into()),
                    WIDTH,
                    SettingValue::Text("wide".into()),
                )
                .is_err()
        );

        let stored = ApplicationSettingsProvider::load(root.path()).unwrap();
        assert_eq!(stored.settings().drawer_width, Some(360));
        assert_eq!(stored.settings().stage_floor, Some(640));
        assert_eq!(value(&provider, WIDTH), Some(SettingValue::Number(360.0)));

        apply(&mut provider, WIDTH, 320.0).unwrap();
        assert_eq!(provider.settings().drawer_width, None);
    }
}
