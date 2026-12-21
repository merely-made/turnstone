use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(all(test, not(target_arch = "wasm32")))]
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
    fn only_new_interactive_profiles_get_the_project_default() {
        let root = tempfile::tempdir().unwrap();
        let load = |fresh| ChromeLayout::load_interactive(root.path(), fresh, true).unwrap();
        assert!(!load(false).activity_rail);
        assert!(load(true).activity_rail);
        assert!(load(false).activity_rail);
        ChromeLayout::default().save(root.path()).unwrap();
        assert!(!load(true).activity_rail);
        std::fs::write(
            root.path().join("chrome-layout.json"),
            r#"{"toolbar_bottom":true}"#,
        )
        .unwrap();
        let old = load(false);
        assert!(old.toolbar_bottom && !old.activity_rail);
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
    pub activity_rail: bool,
    pub document_rail: bool,
    pub document_tabs: TabEdge,
    pub window_button_icons: WindowButtonIcons,
}

#[cfg(not(target_arch = "wasm32"))]
impl ChromeLayout {
    pub fn load_interactive(root: &Path, fresh: bool, activity_rail: bool) -> io::Result<Self> {
        if fresh && !root.join("chrome-layout.json").try_exists()? {
            let layout = Self {
                activity_rail,
                ..Self::default()
            };
            layout.save(root)?;
            return Ok(layout);
        }
        Self::load(root)
    }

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawer {
    pub width: f32,
    pub docked: bool,
}

impl Drawer {
    pub const WIDTH: f32 = 320.0;
    pub const STAGE_MIN: f32 = 580.0;

    pub fn in_workspace(available: f32, scale: f32, zoom: f32) -> Self {
        let width = available.max(0.0) / scale;
        Self {
            width: (Self::WIDTH * zoom).min(width),
            docked: width >= (Self::WIDTH + Self::STAGE_MIN) * zoom,
        }
    }
}

#[test]
fn drawer_accounts_for_rail_widths_and_device_and_ui_scale() {
    for rails in [0.0, 56.0, 200.0] {
        for (scale, zoom) in [(1.0, 1.0), (2.0, 1.25)] {
            let after_rails =
                |window: f32| Drawer::in_workspace((window - rails) * scale * zoom, scale, zoom);
            assert!(!after_rails(rails + 899.0).docked);
            let at_limit = after_rails(rails + 900.0);
            assert!(at_limit.docked);
            assert_eq!(at_limit.width, 320.0 * zoom);
            assert_eq!(after_rails(rails + 250.0).width, 250.0 * zoom);
        }
    }
}
