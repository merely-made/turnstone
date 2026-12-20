use super::*;

impl ThemeMode {
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            Some("hc_light") => Self::HcLight,
            Some("hc_dark") => Self::HcDark,
            Some(value) if value.starts_with("custom:") && value.len() > 7 => {
                Self::Custom(value[7..].into())
            },
            _ => Self::System,
        }
    }

    pub fn tabard(&self, system_dark: bool) -> tabard::theme::registry::Mode {
        use tabard::theme::registry::Mode;
        match self {
            Self::System if !system_dark => Mode::Light,
            Self::Light => Mode::Light,
            Self::System | Self::Dark => Mode::Dark,
            Self::HcLight => Mode::HcLight,
            Self::HcDark => Mode::HcDark,
            Self::Custom(key) => Mode::Custom(key.clone()),
        }
    }
}
