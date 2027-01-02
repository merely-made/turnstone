use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NewWindows {
    #[default]
    Ask,
    Open,
    Block,
}

impl NewWindows {
    pub const ALL: [Self; 3] = [Self::Ask, Self::Open, Self::Block];

    pub(crate) fn offer_unverified_link(self) -> bool {
        match self {
            Self::Ask | Self::Open => true,
            Self::Block => false,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ask => "Ask",
            Self::Open => "Open them",
            Self::Block => "Block them",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SiteSettings {
    #[serde(default)]
    pub viewer: Option<String>,
    #[serde(default)]
    pub zoom: Option<f32>,
    #[serde(default)]
    pub new_windows: NewWindows,
    #[serde(default)]
    pub unfiltered: bool,
}

impl SiteSettings {
    pub fn set(&self) -> usize {
        usize::from(self.viewer.is_some())
            + usize::from(self.zoom.is_some())
            + usize::from(self.new_windows != NewWindows::Ask)
            + usize::from(self.unfiltered)
    }
}

#[test]
fn an_address_alone_can_only_be_offered_or_blocked() {
    assert!(NewWindows::Ask.offer_unverified_link());
    assert!(NewWindows::Open.offer_unverified_link());
    assert!(!NewWindows::Block.offer_unverified_link());
}
