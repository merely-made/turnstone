// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Where the chrome sits: the four placement rows Settings shows in place of
//! the `Panes` menu's old rows (Unified UI 1, synthesis D26). They read and
//! write `chrome-layout.json`, the file the shell's own `ChromeLayout` loads,
//! so a row and the Rail's `Tabs` button change one value.

use super::*;
use crate::chrome_layout::{ChromeLayout, TabEdge};

const RAIL: &str = "chrome.rail.visible";
const TABS: &str = "chrome.tabs.visible";
const TOOLBAR_EDGE: &str = "chrome.toolbar.edge";
const TABS_EDGE: &str = "chrome.tabs.edge";

const TOOLBAR_EDGES: [(&str, &str); 2] = [("top", "Top"), ("bottom", "Bottom")];
const TAB_EDGES: [(&str, &str); 4] = [
    ("top", "Top"),
    ("bottom", "Bottom"),
    ("left", "Left"),
    ("right", "Right"),
];

fn tab_edge_value(edge: TabEdge) -> &'static str {
    match edge {
        TabEdge::Top => "top",
        TabEdge::Bottom => "bottom",
        TabEdge::Left => "left",
        TabEdge::Right => "right",
    }
}

fn tab_edge_from_value(value: &str) -> Option<TabEdge> {
    match value {
        "top" => Some(TabEdge::Top),
        "bottom" => Some(TabEdge::Bottom),
        "left" => Some(TabEdge::Left),
        "right" => Some(TabEdge::Right),
        _ => None,
    }
}

fn toggle_spec(id: &str, label: &str, value: bool) -> SettingSpec {
    SettingSpec {
        id: id.into(),
        label: label.into(),
        scope: SettingScope::Application,
        movement: SettingMovement::LocalOnly,
        mutability: SettingMutability::Live,
        security: SettingSecurity::Ordinary,
        control: SettingControl::Toggle,
        value: SettingValue::Boolean(value),
    }
}

fn wrong_kind(setting_id: &str, expected: &str, got: &SettingValue) -> SettingsError {
    SettingsError::InvalidValue {
        setting_id: setting_id.into(),
        message: format!("expected {expected}, got {got:?}"),
    }
}

/// Change one axis of `layout`. `None` when `setting_id` names some other
/// setting.
fn change(
    layout: &mut ChromeLayout,
    setting_id: &str,
    value: &SettingValue,
) -> Option<Result<(), SettingsError>> {
    Some(match (setting_id, value) {
        (RAIL, SettingValue::Boolean(shown)) => {
            layout.activity_rail = *shown;
            Ok(())
        },
        (TABS, SettingValue::Boolean(shown)) => {
            layout.document_rail = *shown;
            Ok(())
        },
        (TOOLBAR_EDGE, SettingValue::Text(edge)) => match edge.as_str() {
            "top" | "bottom" => {
                layout.toolbar_bottom = edge.as_str() == "bottom";
                Ok(())
            },
            _ => Err(invalid_choice(TOOLBAR_EDGE, edge, &TOOLBAR_EDGES)),
        },
        (TABS_EDGE, SettingValue::Text(edge)) => match tab_edge_from_value(edge) {
            Some(edge) => {
                layout.document_tabs = edge;
                Ok(())
            },
            None => Err(invalid_choice(TABS_EDGE, edge, &TAB_EDGES)),
        },
        (RAIL | TABS, other) => Err(wrong_kind(setting_id, "Boolean", other)),
        (TOOLBAR_EDGE | TABS_EDGE, other) => Err(wrong_kind(setting_id, "Text", other)),
        _ => return None,
    })
}

impl ApplicationSettingsProvider {
    /// The placement stored under this provider's data root, read now. `None`
    /// when the file is there and cannot be read.
    pub(crate) fn chrome_layout(&self) -> Option<ChromeLayout> {
        ChromeLayout::load(&self.data_root).ok()
    }

    /// The four rows. An unreadable file describes what Turnstone ships, and
    /// `apply_chrome_placement` then refuses to write over it.
    pub(super) fn chrome_placement_specs(&self) -> Vec<SettingSpec> {
        let layout = self.chrome_layout().unwrap_or_default();
        vec![
            toggle_spec(RAIL, "Show Rail", layout.activity_rail),
            toggle_spec(TABS, "Show tabs", layout.document_rail),
            Self::application_choice_spec(
                TOOLBAR_EDGE,
                "Toolbar edge",
                if layout.toolbar_bottom {
                    "bottom"
                } else {
                    "top"
                },
                &TOOLBAR_EDGES,
                SettingMovement::LocalOnly,
            ),
            Self::application_choice_spec(
                TABS_EDGE,
                "Tabs edge",
                tab_edge_value(layout.document_tabs),
                &TAB_EDGES,
                SettingMovement::LocalOnly,
            ),
        ]
    }

    /// Write one placement row through to `chrome-layout.json`. `None` when
    /// `setting_id` names some other setting. The stored layout is read first,
    /// so a row changes its own axis and keeps what the Rail last saved.
    pub(super) fn apply_chrome_placement(
        &self,
        setting_id: &str,
        value: &SettingValue,
    ) -> Option<Result<(), SettingsError>> {
        // Settle whose setting this is, and whether the value fits, before
        // the file is touched.
        if let Err(error) = change(&mut ChromeLayout::default(), setting_id, value)? {
            return Some(Err(error));
        }
        let mut layout = match ChromeLayout::load(&self.data_root) {
            Ok(layout) => layout,
            Err(error) => {
                return Some(Err(SettingsError::Storage(format!(
                    "Chrome placement was not loaded: {error}. The existing file is preserved."
                ))));
            },
        };
        let _ = change(&mut layout, setting_id, value);
        Some(
            layout
                .save(&self.data_root)
                .map_err(|error| SettingsError::Storage(error.to_string())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference() -> SettingsRef {
        SettingsRef(APPLICATION_REFERENCE.into())
    }

    fn provider(root: &std::path::Path) -> ApplicationSettingsProvider {
        ApplicationSettingsProvider::from_settings(root, ApplicationSettings::default())
    }

    fn described(provider: &ApplicationSettingsProvider, id: &str) -> Option<SettingValue> {
        provider
            .describe(&reference())
            .unwrap()
            .into_iter()
            .find(|spec| spec.id == id)
            .map(|spec| spec.value)
    }

    #[test]
    fn placement_rows_describe_and_write_the_shells_own_layout_file() {
        let root = tempfile::tempdir().unwrap();
        let mut provider = provider(root.path());
        assert_eq!(
            described(&provider, RAIL),
            Some(SettingValue::Boolean(true))
        );
        assert_eq!(
            described(&provider, TABS),
            Some(SettingValue::Boolean(false))
        );
        assert_eq!(
            described(&provider, TOOLBAR_EDGE),
            Some(SettingValue::Text("top".into()))
        );
        assert_eq!(
            described(&provider, TABS_EDGE),
            Some(SettingValue::Text("top".into()))
        );

        // The Rail's own button saved this; a row must keep it.
        ChromeLayout {
            document_rail: true,
            ..ChromeLayout::default()
        }
        .save(root.path())
        .unwrap();
        assert_eq!(
            described(&provider, TABS),
            Some(SettingValue::Boolean(true))
        );

        provider
            .apply(&reference(), RAIL, SettingValue::Boolean(false))
            .unwrap();
        assert_eq!(
            described(&provider, RAIL),
            Some(SettingValue::Boolean(false))
        );
        provider
            .apply(
                &reference(),
                TOOLBAR_EDGE,
                SettingValue::Text("bottom".into()),
            )
            .unwrap();
        provider
            .apply(&reference(), TABS_EDGE, SettingValue::Text("left".into()))
            .unwrap();
        assert_eq!(
            ChromeLayout::load(root.path()).unwrap(),
            ChromeLayout {
                toolbar_bottom: true,
                activity_rail: false,
                document_rail: true,
                document_tabs: TabEdge::Left,
            }
        );
        assert_eq!(
            described(&provider, TABS_EDGE),
            Some(SettingValue::Text("left".into()))
        );

        provider
            .apply(&reference(), TABS, SettingValue::Boolean(false))
            .unwrap();
        provider
            .apply(&reference(), TOOLBAR_EDGE, SettingValue::Text("top".into()))
            .unwrap();
        let layout = ChromeLayout::load(root.path()).unwrap();
        assert!(!layout.document_rail && !layout.toolbar_bottom && !layout.activity_rail);
    }

    #[test]
    fn placement_rows_refuse_a_wrong_value_and_an_unreadable_file() {
        let root = tempfile::tempdir().unwrap();
        let mut provider = provider(root.path());
        for (id, value) in [
            (RAIL, SettingValue::Text("on".into())),
            (TABS, SettingValue::Number(1.0)),
            (TOOLBAR_EDGE, SettingValue::Text("left".into())),
            (TOOLBAR_EDGE, SettingValue::Boolean(true)),
            (TABS_EDGE, SettingValue::Text("middle".into())),
        ] {
            assert!(
                matches!(
                    provider.apply(&reference(), id, value),
                    Err(SettingsError::InvalidValue { .. })
                ),
                "{id} must refuse a value that does not fit"
            );
        }
        assert!(!root.path().join("chrome-layout.json").exists());

        let path = root.path().join("chrome-layout.json");
        std::fs::write(&path, b"not json").unwrap();
        assert!(matches!(
            provider.apply(&reference(), RAIL, SettingValue::Boolean(true)),
            Err(SettingsError::Storage(_))
        ));
        assert_eq!(std::fs::read(&path).unwrap(), b"not json");
        assert_eq!(
            described(&provider, RAIL),
            Some(SettingValue::Boolean(true))
        );
    }

    #[test]
    fn a_placement_row_reaches_the_shell_as_its_own_layout_action() {
        let root = tempfile::tempdir().unwrap();
        let mut provider = provider(root.path());
        let live = crate::settings_pane::LiveSettingsHandle::from_provider(provider.clone());
        assert!(live.take_actions().is_empty(), "the first reading is quiet");

        provider
            .apply(&reference(), RAIL, SettingValue::Boolean(false))
            .unwrap();
        live.publish_provider(&provider);
        assert!(matches!(
            live.take_actions().as_slice(),
            [crate::action::Action::SetChromeLayout(layout)] if !layout.activity_rail
        ));

        live.publish_provider(&provider);
        assert!(live.take_actions().is_empty(), "an unchanged file is quiet");
    }

    #[test]
    fn the_shells_own_layout_change_echoes_once_and_then_settles() {
        let root = tempfile::tempdir().unwrap();
        let provider = provider(root.path());
        let live = crate::settings_pane::LiveSettingsHandle::from_provider(provider.clone());
        assert!(live.take_actions().is_empty());

        // The Rail's `Tabs` button: the shell changes its layout and saves it.
        let shell = ChromeLayout {
            document_rail: true,
            ..ChromeLayout::default()
        };
        shell.save(root.path()).unwrap();
        live.publish_provider(&provider);
        let echoed = live.take_actions();
        assert!(
            matches!(echoed.as_slice(), [crate::action::Action::SetChromeLayout(layout)] if *layout == shell),
            "the echo carries the layout the shell already holds: {echoed:?}"
        );

        // Applying the echo saves the same layout, which queues nothing more.
        shell.save(root.path()).unwrap();
        for _ in 0..3 {
            live.publish_provider(&provider);
            assert!(live.take_actions().is_empty(), "a saved echo does not loop");
        }
    }
}
