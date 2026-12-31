use pandect::{HistorySessions, NewTileOpens};

use super::*;
use crate::history_page::{
    DEFAULT_LIST_ROWS, DEFAULT_TRAIL_PAGES, DEFAULT_UNFINISHED_PERCENT, MAX_LIST_ROWS,
    MAX_TRAIL_PAGES,
};

pub(crate) const OPEN: &str = "history_page.open";
pub(crate) const SESSIONS: &str = "history_page.sessions";
pub(crate) const ADDRESS_BAR: &str = "history_page.address_bar";
pub(crate) const LAST_TRAIL: &str = "history_page.last_trail";
pub(crate) const UNFINISHED: &str = "history_page.unfinished";
pub(crate) const KEEP_COMING_BACK: &str = "history_page.keep_coming_back";
pub(crate) const LIST_ROWS: &str = "history_page.list_rows";
pub(crate) const TRAIL_PAGES: &str = "history_page.trail_pages";
pub(crate) const UNFINISHED_PERCENT: &str = "history_page.unfinished_percent";

const OPEN_OPTIONS: [(&str, &str); 2] = [
    ("history_page", "History page"),
    ("address_bar", "Address bar only"),
];

const SESSIONS_OPTIONS: [(&str, &str); 2] = [
    ("all", "All sessions"),
    ("current", "This session"),
];

pub(crate) fn open_value(open: NewTileOpens) -> &'static str {
    match open {
        NewTileOpens::HistoryPage => "history_page",
        NewTileOpens::AddressBar => "address_bar",
    }
}

fn open_from_value(value: &str) -> Option<NewTileOpens> {
    match value {
        "history_page" => Some(NewTileOpens::HistoryPage),
        "address_bar" => Some(NewTileOpens::AddressBar),
        _ => None,
    }
}

pub(crate) fn sessions_value(sessions: HistorySessions) -> &'static str {
    match sessions {
        HistorySessions::All => "all",
        HistorySessions::Current => "current",
    }
}

fn sessions_from_value(value: &str) -> Option<HistorySessions> {
    match value {
        "all" => Some(HistorySessions::All),
        "current" => Some(HistorySessions::Current),
        _ => None,
    }
}

pub(super) fn differs(a: &ApplicationSettings, b: &ApplicationSettings) -> bool {
    a.history_page != b.history_page
}

fn number_spec(id: &str, label: &str, min: f64, max: f64, value: f64) -> SettingSpec {
    SettingSpec {
        id: id.into(),
        label: label.into(),
        scope: SettingScope::Application,
        movement: SettingMovement::LocalOnly,
        mutability: SettingMutability::Live,
        security: SettingSecurity::Ordinary,
        control: SettingControl::Number {
            min: Some(min),
            max: Some(max),
            step: Some(1.0),
        },
        value: SettingValue::Number(value),
    }
}

impl ApplicationSettingsProvider {
    pub(super) fn history_page_specs(&self) -> Vec<SettingSpec> {
        let hp = &self.settings.history_page;
        vec![
            Self::application_choice_spec(
                OPEN,
                "Ctrl+T opens",
                open_value(hp.open),
                &OPEN_OPTIONS,
                SettingMovement::LocalOnly,
            ),
            Self::application_choice_spec(
                SESSIONS,
                "History page sessions",
                sessions_value(hp.sessions),
                &SESSIONS_OPTIONS,
                SettingMovement::LocalOnly,
            ),
            Self::application_toggle_spec(
                ADDRESS_BAR,
                "History page: show address bar",
                hp.address_bar,
            ),
            Self::application_toggle_spec(
                LAST_TRAIL,
                "History page: show last trail",
                hp.last_trail,
            ),
            Self::application_toggle_spec(
                UNFINISHED,
                "History page: show unfinished pages",
                hp.unfinished,
            ),
            Self::application_toggle_spec(
                KEEP_COMING_BACK,
                "History page: show keep coming back to",
                hp.keep_coming_back,
            ),
            number_spec(
                LIST_ROWS,
                "History page: rows in each list",
                1.0,
                MAX_LIST_ROWS as f64,
                hp.list_rows.unwrap_or(DEFAULT_LIST_ROWS) as f64,
            ),
            number_spec(
                TRAIL_PAGES,
                "History page: pages in the drawn trail",
                1.0,
                MAX_TRAIL_PAGES as f64,
                hp.trail_pages.unwrap_or(DEFAULT_TRAIL_PAGES) as f64,
            ),
            number_spec(
                UNFINISHED_PERCENT,
                "History page: unfinished threshold (%)",
                10.0,
                99.0,
                f64::from(hp.unfinished_percent.unwrap_or(DEFAULT_UNFINISHED_PERCENT)),
            ),
        ]
    }

    pub(super) fn apply_history_page(
        candidate: &mut ApplicationSettings,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        let hp = &mut candidate.history_page;
        match setting_id {
            OPEN => Some(match value {
                SettingValue::Text(v) => open_from_value(v)
                    .map(|open| hp.open = open)
                    .ok_or_else(|| invalid_choice(OPEN, v, &OPEN_OPTIONS)),
                other => Err(SettingsError::InvalidValue {
                    setting_id: OPEN.into(),
                    message: format!("expected Text, got {other:?}"),
                }),
            }),
            SESSIONS => Some(match value {
                SettingValue::Text(v) => sessions_from_value(v)
                    .map(|sessions| hp.sessions = sessions)
                    .ok_or_else(|| invalid_choice(SESSIONS, v, &SESSIONS_OPTIONS)),
                other => Err(SettingsError::InvalidValue {
                    setting_id: SESSIONS.into(),
                    message: format!("expected Text, got {other:?}"),
                }),
            }),
            ADDRESS_BAR | LAST_TRAIL | UNFINISHED | KEEP_COMING_BACK => Some(match value {
                SettingValue::Boolean(on) => {
                    match setting_id {
                        ADDRESS_BAR => hp.address_bar = *on,
                        LAST_TRAIL => hp.last_trail = *on,
                        UNFINISHED => hp.unfinished = *on,
                        KEEP_COMING_BACK => hp.keep_coming_back = *on,
                        _ => unreachable!(),
                    }
                    Ok(())
                },
                other => Err(SettingsError::InvalidValue {
                    setting_id: setting_id.into(),
                    message: format!("expected Boolean, got {other:?}"),
                }),
            }),
            LIST_ROWS => Some(match value {
                SettingValue::Number(n)
                    if n.is_finite() && (1.0..=MAX_LIST_ROWS as f64).contains(n) =>
                {
                    let rows = n.round() as usize;
                    hp.list_rows = (rows != DEFAULT_LIST_ROWS).then_some(rows);
                    Ok(())
                },
                other => Err(SettingsError::InvalidValue {
                    setting_id: LIST_ROWS.into(),
                    message: format!("expected Number in 1..={MAX_LIST_ROWS}, got {other:?}"),
                }),
            }),
            TRAIL_PAGES => Some(match value {
                SettingValue::Number(n)
                    if n.is_finite() && (1.0..=MAX_TRAIL_PAGES as f64).contains(n) =>
                {
                    let pages = n.round() as usize;
                    hp.trail_pages = (pages != DEFAULT_TRAIL_PAGES).then_some(pages);
                    Ok(())
                },
                other => Err(SettingsError::InvalidValue {
                    setting_id: TRAIL_PAGES.into(),
                    message: format!("expected Number in 1..={MAX_TRAIL_PAGES}, got {other:?}"),
                }),
            }),
            UNFINISHED_PERCENT => Some(match value {
                SettingValue::Number(n) if n.is_finite() && (10.0..=99.0).contains(n) => {
                    let pct = n.round() as u8;
                    hp.unfinished_percent = (pct != DEFAULT_UNFINISHED_PERCENT).then_some(pct);
                    Ok(())
                },
                other => Err(SettingsError::InvalidValue {
                    setting_id: UNFINISHED_PERCENT.into(),
                    message: format!("expected Number in 10..=99, got {other:?}"),
                }),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_page_settings_describe_defaults_and_persist_changes() {
        let root = tempfile::tempdir().unwrap();
        let reference = SettingsRef(APPLICATION_REFERENCE.into());
        let mut provider =
            ApplicationSettingsProvider::from_settings(root.path(), ApplicationSettings::default());
        let spec_val = |provider: &ApplicationSettingsProvider, id: &str| {
            provider
                .describe(&reference)
                .unwrap()
                .into_iter()
                .find(|spec| spec.id == id)
                .map(|spec| spec.value)
        };
        assert_eq!(spec_val(&provider, OPEN), Some(SettingValue::Text("history_page".into())));
        assert_eq!(spec_val(&provider, SESSIONS), Some(SettingValue::Text("all".into())));
        assert_eq!(spec_val(&provider, ADDRESS_BAR), Some(SettingValue::Boolean(true)));
        assert_eq!(spec_val(&provider, LIST_ROWS), Some(SettingValue::Number(6.0)));
        assert_eq!(spec_val(&provider, TRAIL_PAGES), Some(SettingValue::Number(12.0)));
        assert_eq!(spec_val(&provider, UNFINISHED_PERCENT), Some(SettingValue::Number(90.0)));

        provider
            .apply(&reference, SESSIONS, SettingValue::Text("current".into()))
            .unwrap();
        provider
            .apply(&reference, UNFINISHED, SettingValue::Boolean(false))
            .unwrap();
        provider
            .apply(&reference, LIST_ROWS, SettingValue::Number(8.0))
            .unwrap();
        assert!(provider.apply(&reference, OPEN, SettingValue::Text("nope".into())).is_err());
        assert!(provider.apply(&reference, LIST_ROWS, SettingValue::Number(0.0)).is_err());

        let reopened = ApplicationSettingsProvider::load(root.path()).unwrap();
        assert_eq!(reopened.settings().history_page.sessions, HistorySessions::Current);
        assert!(!reopened.settings().history_page.unfinished);
        assert_eq!(reopened.settings().history_page.list_rows, Some(8));

        // Shipped numbers and defaults are stored as unset so `history_page` stays out of the file.
        provider
            .apply(&reference, SESSIONS, SettingValue::Text("all".into()))
            .unwrap();
        provider
            .apply(&reference, UNFINISHED, SettingValue::Boolean(true))
            .unwrap();
        provider
            .apply(
                &reference,
                LIST_ROWS,
                SettingValue::Number(DEFAULT_LIST_ROWS as f64),
            )
            .unwrap();
        provider
            .apply(
                &reference,
                TRAIL_PAGES,
                SettingValue::Number(DEFAULT_TRAIL_PAGES as f64),
            )
            .unwrap();
        provider
            .apply(
                &reference,
                UNFINISHED_PERCENT,
                SettingValue::Number(f64::from(DEFAULT_UNFINISHED_PERCENT)),
            )
            .unwrap();
        assert_eq!(provider.settings().history_page.list_rows, None);
        assert_eq!(provider.settings().history_page.trail_pages, None);
        assert_eq!(provider.settings().history_page.unfinished_percent, None);
        let written =
            std::fs::read_to_string(pandect::application_settings_path(root.path())).unwrap();
        assert!(!written.contains("history_page"));
    }
}
