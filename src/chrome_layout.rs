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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_layout_files_without_the_field_get_the_rail() {
        let layout: ChromeLayout =
            serde_json::from_str(r#"{"toolbar_bottom":true,"document_tabs":"left"}"#).unwrap();
        assert!(layout.activity_rail);
        assert!(layout.toolbar_bottom);
        assert_eq!(layout.document_tabs, TabEdge::Left);
    }

    #[test]
    fn the_rail_is_on_by_default_and_a_saved_false_stays_off() {
        assert!(ChromeLayout::default().activity_rail);
        let layout: ChromeLayout = serde_json::from_str(r#"{"activity_rail":false}"#).unwrap();
        assert!(!layout.activity_rail);
        let layout: ChromeLayout = serde_json::from_str("{}").unwrap();
        assert!(layout.activity_rail);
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
            };
            layout.save(root.path()).unwrap();
            assert_eq!(ChromeLayout::load(root.path()).unwrap(), layout);
        }
    }
}

/// The widest the bar's centre pill grows, in layout pixels at zoom 1 (Unified
/// UI 1). Read here and nowhere else, so a setting can take its place.
pub const ADDRESS_PILL_MAX_WIDTH: f32 = 560.0;
/// The least width each drag strip beside the pill keeps, at zoom 1, while
/// the pill has any width left to give. A tiny bar has no strips.
pub const ADDRESS_DRAG_STRIP_MIN: f32 = 24.0;
/// The same on a compact bar, where the pill needs the room more.
pub const ADDRESS_DRAG_STRIP_MIN_COMPACT: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromeLayout {
    pub toolbar_bottom: bool,
    /// The Activity Rail on the left. On by default, so a saved layout that
    /// lacks the field also gets it; a saved `false` stays off.
    pub activity_rail: bool,
    /// Show the grouped reading-tab navigator beside the activity buttons.
    pub document_rail: bool,
    pub document_tabs: TabEdge,
}

impl Default for ChromeLayout {
    fn default() -> Self {
        Self {
            toolbar_bottom: false,
            activity_rail: true,
            document_rail: false,
            document_tabs: TabEdge::default(),
        }
    }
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
