use super::*;

const NAME: &str = "device.name";
pub(crate) const NAME_FIRST: &str =
    "Give this device a name first, in Settings under \"Name of this device\"";

impl ApplicationSettingsProvider {
    pub(super) fn device_specs(&self) -> Vec<SettingSpec> {
        let name = self.settings.device_label.clone().unwrap_or_default();
        vec![Self::application_text_spec(
            NAME,
            "Name of this device",
            name,
        )]
    }

    pub(super) fn apply_device(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        if setting_id != NAME {
            return None;
        }
        let SettingValue::Text(name) = value else {
            return Some(Err(SettingsError::InvalidValue {
                setting_id: NAME.into(),
                message: format!("expected Text, got {value:?}"),
            }));
        };
        let name = name.trim();
        candidate.device_label = (!name.is_empty()).then(|| name.to_owned());
        Some(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_name_is_stored_trimmed_and_can_be_cleared() {
        let root = tempfile::tempdir().unwrap();
        let reference = SettingsRef(APPLICATION_REFERENCE.into());
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        for (typed, stored) in [(" Kitchen laptop ", Some("Kitchen laptop")), ("  ", None)] {
            provider
                .apply(&reference, NAME, SettingValue::Text(typed.into()))
                .unwrap();
            let kept = ApplicationSettingsProvider::load(root.path()).unwrap();
            assert_eq!(kept.settings().device_label.as_deref(), stored);
        }
    }
}
