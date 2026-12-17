// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Product chrome placement, independent of pane topology and document identity.
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabEdge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

/// Icon size of the minimize, maximize and close buttons. Their 30px boxes
/// stay put, so the toolbar's width budget does not depend on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowButtonIcons {
    Small,
    #[default]
    Medium,
    Large,
}

impl WindowButtonIcons {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// Icon width and height in layout pixels.
    pub fn px(self) -> f32 {
        match self {
            Self::Small => 10.0,
            Self::Medium => 12.0,
            Self::Large => 16.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Small window buttons",
            Self::Medium => "Medium window buttons",
            Self::Large => "Large window buttons",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_layout_files_keep_toolbar_navigation() {
        let layout: ChromeLayout =
            serde_json::from_str(r#"{"toolbar_bottom":true,"document_tabs":"left"}"#).unwrap();
        assert!(!layout.activity_rail);
        assert!(layout.toolbar_bottom);
        assert_eq!(layout.window_button_icons, WindowButtonIcons::Medium);
        assert_eq!(layout.document_tabs, TabEdge::Left);
    }

    #[test]
    fn placement_choices_survive_a_cold_load() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            ChromeLayout::load(root.path()).unwrap(),
            ChromeLayout::default()
        );
        for document_tabs in [TabEdge::Top, TabEdge::Bottom, TabEdge::Left, TabEdge::Right] {
            let layout = ChromeLayout {
                toolbar_bottom: true,
                activity_rail: true,
                document_rail: true,
                document_tabs,
                ..ChromeLayout::default()
            };
            layout.save(root.path()).unwrap();
            assert_eq!(ChromeLayout::load(root.path()).unwrap(), layout);
        }
        for window_button_icons in WindowButtonIcons::ALL {
            let layout = ChromeLayout {
                window_button_icons,
                ..ChromeLayout::default()
            };
            layout.save(root.path()).unwrap();
            assert_eq!(ChromeLayout::load(root.path()).unwrap(), layout);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromeLayout {
    pub toolbar_bottom: bool,
    /// Optional activity navigation; the browser toolbar is the default.
    pub activity_rail: bool,
    /// Show the grouped reading-tab navigator beside the activity buttons.
    pub document_rail: bool,
    pub document_tabs: TabEdge,
    pub window_button_icons: WindowButtonIcons,
}

impl ChromeLayout {
    pub fn load(root: &Path) -> io::Result<Self> {
        match std::fs::read(root.join("chrome-layout.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }
    pub fn save(self, root: &Path) -> io::Result<()> {
        std::fs::create_dir_all(root)?;
        let path = root.join("chrome-layout.json");
        let temp = root.join(format!("chrome-layout.{}.tmp", std::process::id()));
        std::fs::write(
            &temp,
            serde_json::to_vec_pretty(&self).map_err(io::Error::other)?,
        )?;
        std::fs::rename(temp, path)
    }
}
