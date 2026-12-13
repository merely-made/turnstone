// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Local settings for the personal document owner. Read when custody binds.
use super::*;
use pandect::document::{Kind, Settings, Trigger};

const DOMAIN: &str = "turnstone.personal";
const TRIGGERS: [(&str, &str, Trigger); 4] = [
    ("history.save", "Keep a version when saving", Trigger::Save),
    (
        "history.macro",
        "Keep a version before a macro",
        Trigger::BeforeMacro,
    ),
    (
        "history.batch",
        "Keep a version before destructive batches",
        Trigger::BeforeDestructiveBatch,
    ),
    (
        "history.close",
        "Keep unsaved drafts when closing",
        Trigger::DirtyClose,
    ),
];
const EVIDENCE: [(&str, &str, Kind); 5] = [
    (
        "history.citations",
        "Keep citation and passage resolutions",
        Kind::Resolution,
    ),
    (
        "history.verification",
        "Keep verification evidence",
        Kind::Verification,
    ),
    (
        "history.computations",
        "Keep deliberate computation results",
        Kind::Computation,
    ),
    (
        "history.includes",
        "Keep resolved inclusions",
        Kind::Inclusion,
    ),
    ("history.lookups", "Keep dictionary lookups", Kind::Lexical),
];
fn toggle(id: &str, label: &str, on: bool) -> SettingSpec {
    SettingSpec {
        id: id.into(),
        label: label.into(),
        scope: SettingScope::Application,
        movement: SettingMovement::LocalOnly,
        mutability: SettingMutability::RestartRequired,
        security: SettingSecurity::Ordinary,
        control: SettingControl::Toggle,
        value: SettingValue::Boolean(on),
    }
}
impl ApplicationSettingsProvider {
    pub(super) fn document_specs(&self) -> Vec<SettingSpec> {
        let fallback = Settings::default();
        let config = self
            .settings
            .document_history
            .get(DOMAIN)
            .unwrap_or(&fallback);
        let mut specs = Vec::new();
        for (id, label, why) in TRIGGERS {
            specs.push(toggle(id, label, config.triggers.enabled.contains(&why)));
        }
        let p = &config.evidence;
        for (id, label, kind) in EVIDENCE {
            specs.push(toggle(
                id,
                label,
                (p.selected.contains(&kind) || p.include.contains(&kind))
                    && !p.exclude.contains(&kind),
            ));
        }
        specs
    }
    pub(super) fn apply_document(
        settings: &mut ApplicationSettings,
        id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        let SettingValue::Boolean(on) = value else {
            return None;
        };
        if let Some((_, _, why)) = TRIGGERS.into_iter().find(|row| row.0 == id) {
            let events = &mut settings
                .document_history
                .entry(DOMAIN.into())
                .or_default()
                .triggers
                .enabled;
            if *on {
                events.insert(why);
            } else {
                events.remove(&why);
            }
            return Some(Ok(()));
        }
        if let Some((_, _, kind)) = EVIDENCE.into_iter().find(|row| row.0 == id) {
            let p = &mut settings
                .document_history
                .entry(DOMAIN.into())
                .or_default()
                .evidence;
            if *on {
                p.exclude.remove(&kind);
                p.include.insert(kind);
            } else {
                p.include.remove(&kind);
                p.exclude.insert(kind);
            }
            p.revision = uuid::Uuid::new_v4().to_string();
            return Some(Ok(()));
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabling_save_preserves_manual_capture_and_other_triggers() {
        let mut settings = ApplicationSettings::default();
        ApplicationSettingsProvider::apply_document(
            &mut settings,
            "history.save",
            &SettingValue::Boolean(false),
        )
        .unwrap()
        .unwrap();
        let t = &settings.document_history[DOMAIN].triggers;
        assert!(t.due(Trigger::Manual, false, 0));
        assert!(!t.due(Trigger::Save, true, 0));
        assert!(t.due(Trigger::DirtyClose, true, 0));
    }
}
