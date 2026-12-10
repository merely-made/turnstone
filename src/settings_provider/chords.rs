// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The browser chords as application settings: one text row per command,
//! stored only where a person's chord differs from the shipped one
//! (synthesis D24, D29).

use super::*;
use crate::shell_services::{BrowserChords, BrowserCommand, KeyChord};

/// A chord setting's id is this prefix and its command's id.
const PREFIX: &str = "chords.";
const HOW: &str = "Write keys such as ctrl+l or alt+left, two separated by a comma, or leave empty for none";

impl ApplicationSettingsProvider {
    pub(super) fn application_text_spec(id: &str, label: &str, value: String) -> SettingSpec {
        SettingSpec {
            id: id.into(),
            label: label.into(),
            scope: SettingScope::Application,
            movement: SettingMovement::LocalOnly,
            mutability: SettingMutability::Live,
            security: SettingSecurity::Ordinary,
            control: SettingControl::Text,
            value: SettingValue::Text(value),
        }
    }

    pub(super) fn chord_specs(&self) -> Vec<SettingSpec> {
        let chords = BrowserChords::with_stored(&self.settings.key_chords);
        BrowserCommand::all()
            .map(|command| {
                Self::application_text_spec(
                    &format!("{PREFIX}{}", command.id()),
                    &format!("{} keys", command.label()),
                    chords.text(command),
                )
            })
            .collect()
    }

    /// Apply a chord setting to `candidate`. `None` when `setting_id` names
    /// some other setting.
    pub(super) fn apply_chord(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        let command = BrowserCommand::from_id(setting_id.strip_prefix(PREFIX)?)?;
        let invalid = |message: String| SettingsError::InvalidValue {
            setting_id: setting_id.into(),
            message,
        };
        let SettingValue::Text(text) = value else {
            return Some(Err(invalid(format!("expected Text, got {value:?}"))));
        };
        let Some(list) = KeyChord::parse_list(text) else {
            return Some(Err(invalid(HOW.into())));
        };
        let mut chords = BrowserChords::with_stored(&candidate.key_chords);
        if let Some(refusal) = chords.refusal(command, &list) {
            return Some(Err(invalid(refusal)));
        }
        chords.set(command, list);
        let text = chords.text(command);
        if text == command.default_chords() {
            candidate.key_chords.remove(command.id());
        } else {
            candidate.key_chords.insert(command.id().into(), text);
        }
        Some(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_settings_describe_the_shipped_keys_and_store_only_what_differs() {
        let root = tempfile::tempdir().unwrap();
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        let reference = SettingsRef(APPLICATION_REFERENCE.into());
        let value = |provider: &ApplicationSettingsProvider, id: &str| {
            let specs = provider.describe(&reference).unwrap();
            specs.into_iter().find(|spec| spec.id == id).map(|spec| spec.value)
        };
        let mut apply = |provider: &mut ApplicationSettingsProvider, id: &str, text: &str| {
            provider.apply(&reference, id, SettingValue::Text(text.into()))
        };
        assert_eq!(
            value(&provider, "chords.browser.reload"),
            Some(SettingValue::Text("ctrl+r, f5".into()))
        );

        apply(&mut provider, "chords.browser.history", "Ctrl + Y").unwrap();
        apply(&mut provider, "chords.browser.keep", "").unwrap();
        assert!(apply(&mut provider, "chords.browser.keep", "ctrl+l").is_err(), "Address line holds it");
        assert!(apply(&mut provider, "chords.browser.keep", "ctrl+f").is_err(), "Find holds it");
        assert!(apply(&mut provider, "chords.browser.keep", "d").is_err(), "a bare letter is typing");
        assert!(apply(&mut provider, "chords.browser.gone", "ctrl+g").is_err());
        // The chord History gave up is free for another command.
        apply(&mut provider, "chords.browser.downloads", "ctrl+h").unwrap();

        let stored = ApplicationSettingsProvider::load(root.path()).unwrap();
        let chords = &stored.settings().key_chords;
        assert_eq!(chords.get("browser.history").map(String::as_str), Some("ctrl+y"));
        assert_eq!(chords.get("browser.keep").map(String::as_str), Some(""));
        assert_eq!(chords.get("browser.downloads").map(String::as_str), Some("ctrl+h"));
        assert_eq!(value(&stored, "chords.browser.keep"), Some(SettingValue::Text(String::new())));

        // Writing the shipped chord back drops the stored entry.
        apply(&mut provider, "chords.browser.downloads", "ctrl+j").unwrap();
        apply(&mut provider, "chords.browser.history", "ctrl+h").unwrap();
        assert_eq!(provider.settings().key_chords.len(), 1);
    }
}
