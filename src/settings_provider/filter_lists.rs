use super::*;
use crate::filter_lists::Command;

impl ApplicationSettingsProvider {
    pub(super) fn change_filter_lists(&mut self, command: &Command) -> Result<(), SettingsError> {
        let mut candidate = self.current_write_base()?;
        let refused = |message| SettingsError::InvalidValue {
            setting_id: "filters".into(),
            message,
        };
        command.change(&mut candidate).map_err(refused)?;
        self.save_candidate(&candidate)?;
        self.settings = candidate;
        Ok(())
    }
}

pub(super) fn differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.filter_lists != b.filter_lists || a.filter_lists_update != b.filter_lists_update
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_to_the_filter_lists_is_kept_and_leaves_the_other_settings_alone() {
        let root = tempfile::tempdir().unwrap();
        let settings = ApplicationSettings {
            page_cache_mb: Some(80),
            ..Default::default()
        };
        let provider = ApplicationSettingsProvider::from_settings(root.path(), settings);
        let owner = SharedApplicationSettingsOwner::new(provider);
        let address = "https://lists.example/mine.txt";
        let add = Command::Add {
            address: address.to_owned(),
            purpose: fetch::Purpose::Content,
        };
        owner.change_filter_lists(&add).unwrap();
        owner.change_filter_lists(&Command::Update(false)).unwrap();
        let unknown = Command::Use {
            address: "https://lists.example/other.txt".to_owned(),
            on: true,
        };
        assert!(owner.change_filter_lists(&unknown).is_err());
        let stored = ApplicationSettingsProvider::load(root.path()).unwrap();
        assert!(stored.settings().filter_lists[address].on);
        assert!(!stored.settings().filter_lists_update);
        assert_eq!(stored.settings().page_cache_mb, Some(80));
    }
}
