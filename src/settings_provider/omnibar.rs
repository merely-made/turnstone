// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The Omnibar's application settings: what Enter does with plain text for
//! each focus, and the web-search provider (synthesis D18, D19, D22).

use pandect::OmnibarEnter;

use super::*;
use crate::ui::web_search::{
    CUSTOM_PROVIDER, ENTER_FROM_MAP, ENTER_FROM_PAGE, SEARCH_PRESETS, is_search_template,
};

const ENTER_PAGE: &str = "omnibar.enter.page";
const ENTER_MAP: &str = "omnibar.enter.map";
const SEARCH: &str = "omnibar.search";
const SEARCH_TEMPLATE: &str = "omnibar.search.template";

const ENTER_OPTIONS: [(&str, &str); 2] = [("graph", "Find in this map"), ("web", "Search the web")];
/// No provider, as a choice: nothing is sent to a search service.
const NO_PROVIDER: &str = "none";

fn enter_value(enter: OmnibarEnter) -> &'static str {
    match enter {
        OmnibarEnter::Graph => "graph",
        OmnibarEnter::Web => "web",
    }
}

fn enter_from_value(value: &str) -> Option<OmnibarEnter> {
    match value {
        "graph" => Some(OmnibarEnter::Graph),
        "web" => Some(OmnibarEnter::Web),
        _ => None,
    }
}

fn provider_options() -> Vec<(&'static str, &'static str)> {
    std::iter::once((NO_PROVIDER, "None"))
        .chain(SEARCH_PRESETS.iter().map(|preset| (preset.id, preset.label)))
        .chain(std::iter::once((CUSTOM_PROVIDER, "Custom address")))
        .collect()
}

/// Whether two settings differ in any Omnibar choice.
pub(super) fn differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.omnibar_enter_page != b.omnibar_enter_page
        || a.omnibar_enter_map != b.omnibar_enter_map
        || a.omnibar_search != b.omnibar_search
        || a.omnibar_search_template != b.omnibar_search_template
}

impl ApplicationSettingsProvider {
    pub(super) fn omnibar_specs(&self) -> Vec<SettingSpec> {
        let settings = &self.settings;
        let choice = |id, label, value: &str, options: &[(&str, &str)]| {
            Self::application_choice_spec(id, label, value, options, SettingMovement::LocalOnly)
        };
        vec![
            choice(
                ENTER_PAGE,
                "Enter on plain text, from a page",
                enter_value(settings.omnibar_enter_page.unwrap_or(ENTER_FROM_PAGE)),
                &ENTER_OPTIONS,
            ),
            choice(
                ENTER_MAP,
                "Enter on plain text, from the map",
                enter_value(settings.omnibar_enter_map.unwrap_or(ENTER_FROM_MAP)),
                &ENTER_OPTIONS,
            ),
            choice(
                SEARCH,
                "Web search",
                settings.omnibar_search.as_deref().unwrap_or(NO_PROVIDER),
                &provider_options(),
            ),
            Self::application_text_spec(
                SEARCH_TEMPLATE,
                "Custom search address (%s is the query)",
                settings.omnibar_search_template.clone().unwrap_or_default(),
            ),
        ]
    }

    /// Apply an Omnibar setting to `candidate`. `None` when `setting_id`
    /// names some other setting.
    pub(super) fn apply_omnibar(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        if ![ENTER_PAGE, ENTER_MAP, SEARCH, SEARCH_TEMPLATE].contains(&setting_id) {
            return None;
        }
        let SettingValue::Text(value) = value else {
            return Some(Err(SettingsError::InvalidValue {
                setting_id: setting_id.into(),
                message: format!("expected Text, got {value:?}"),
            }));
        };
        let enter = || {
            enter_from_value(value).ok_or_else(|| invalid_choice(setting_id, value, &ENTER_OPTIONS))
        };
        Some(match setting_id {
            ENTER_PAGE => enter().map(|enter| candidate.omnibar_enter_page = Some(enter)),
            ENTER_MAP => enter().map(|enter| candidate.omnibar_enter_map = Some(enter)),
            SEARCH if value == NO_PROVIDER => {
                candidate.omnibar_search = None;
                Ok(())
            },
            SEARCH if provider_options().iter().any(|(id, _)| id == value) => {
                candidate.omnibar_search = Some(value.clone());
                Ok(())
            },
            SEARCH => Err(invalid_choice(SEARCH, value, &provider_options())),
            _ if value.trim().is_empty() => {
                candidate.omnibar_search_template = None;
                Ok(())
            },
            _ if is_search_template(value.trim()) => {
                candidate.omnibar_search_template = Some(value.trim().to_string());
                Ok(())
            },
            _ => Err(SettingsError::InvalidValue {
                setting_id: SEARCH_TEMPLATE.into(),
                message: "Enter an http or https address with %s where the query goes".into(),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(provider: &mut ApplicationSettingsProvider, id: &str, value: &str) -> Result<(), SettingsError> {
        provider.apply(
            &SettingsRef(APPLICATION_REFERENCE.into()),
            id,
            SettingValue::Text(value.into()),
        )
    }

    #[test]
    fn omnibar_settings_describe_their_defaults_and_store_each_choice() {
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
        assert_eq!(value(&provider, ENTER_PAGE), Some(SettingValue::Text("web".into())));
        assert_eq!(value(&provider, ENTER_MAP), Some(SettingValue::Text("graph".into())));
        assert_eq!(value(&provider, SEARCH), Some(SettingValue::Text(NO_PROVIDER.into())));

        apply(&mut provider, ENTER_PAGE, "graph").unwrap();
        apply(&mut provider, SEARCH, "kagi").unwrap();
        apply(&mut provider, SEARCH_TEMPLATE, " https://search.example/?q=%s ").unwrap();
        assert!(apply(&mut provider, ENTER_MAP, "sideways").is_err());
        assert!(apply(&mut provider, SEARCH, "unlisted").is_err());
        assert!(apply(&mut provider, SEARCH_TEMPLATE, "https://search.example/").is_err());

        let stored = ApplicationSettingsProvider::load(root.path()).unwrap();
        let settings = stored.settings();
        assert_eq!(settings.omnibar_enter_page, Some(OmnibarEnter::Graph));
        assert_eq!(settings.omnibar_enter_map, None);
        assert_eq!(settings.omnibar_search.as_deref(), Some("kagi"));
        assert_eq!(
            settings.omnibar_search_template.as_deref(),
            Some("https://search.example/?q=%s")
        );
        apply(&mut provider, SEARCH, "duckduckgo-html").unwrap();
        let reopened = ApplicationSettingsProvider::load(root.path()).unwrap();
        assert_eq!(reopened.settings().omnibar_search.as_deref(), Some("duckduckgo-html"));
        apply(&mut provider, SEARCH, NO_PROVIDER).unwrap();
        assert_eq!(provider.settings().omnibar_search, None);
    }
}
