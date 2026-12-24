use super::*;
use crate::site_data::{DEFAULT_MB, MOST_MB};

const SIZE: &str = "cache.size_mb";

impl ApplicationSettingsProvider {
    pub(super) fn page_cache_specs(&self) -> Vec<SettingSpec> {
        vec![SettingSpec {
            id: SIZE.into(),
            label: "Page cache size in MB (0 turns it off)".into(),
            scope: SettingScope::Application,
            movement: SettingMovement::LocalOnly,
            mutability: SettingMutability::Live,
            security: SettingSecurity::Ordinary,
            control: SettingControl::Number {
                min: Some(0.0),
                max: Some(f64::from(MOST_MB)),
                step: Some(20.0),
            },
            value: SettingValue::Number(f64::from(
                self.settings.page_cache_mb.unwrap_or(DEFAULT_MB),
            )),
        }]
    }

    pub(super) fn apply_page_cache(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        if setting_id != SIZE {
            return None;
        }
        Some(match value {
            SettingValue::Number(mb) if (0.0..=f64::from(MOST_MB)).contains(mb) => {
                candidate.page_cache_mb = Some(mb.round() as u32);
                Ok(())
            },
            other => Err(SettingsError::InvalidValue {
                setting_id: SIZE.into(),
                message: format!("expected Number in 0..={MOST_MB}, got {other:?}"),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_cache_size_starts_at_its_default_and_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let reference = SettingsRef(APPLICATION_REFERENCE.into());
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        let shown =
            |provider: &ApplicationSettingsProvider| provider.page_cache_specs()[0].value.clone();
        assert_eq!(shown(&provider), SettingValue::Number(320.0));
        for (chosen, kept) in [(0.0, 0), (479.9, 480), (2_000.0, 2_000)] {
            provider
                .apply(&reference, SIZE, SettingValue::Number(chosen))
                .unwrap();
            let stored = ApplicationSettingsProvider::load(root.path()).unwrap();
            assert_eq!(stored.settings().page_cache_mb, Some(kept));
            assert_eq!(shown(&stored), SettingValue::Number(f64::from(kept)));
        }
        for refused in [
            SettingValue::Number(-1.0),
            SettingValue::Number(2_001.0),
            SettingValue::Number(f64::NAN),
            SettingValue::Text("320".into()),
        ] {
            assert!(provider.apply(&reference, SIZE, refused).is_err());
        }
        assert_eq!(provider.settings().page_cache_mb, Some(2_000));
    }
}
