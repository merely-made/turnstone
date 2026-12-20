use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddressPage {
    pub node: uuid::Uuid,
    pub focus: crate::surface::FocusTarget,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContextPalette {
    pub at: (f32, f32),
    pub focus: crate::surface::FocusTarget,
    pub link: Option<(uuid::Uuid, String)>,
}

#[derive(Clone, Default, PartialEq)]
pub struct OmnibarState {
    pub open: bool,
    pub mode: OmnibarMode,
    pub text: String,
    pub cursor: usize,
    pub all_selected: bool,
    pub preedit: Option<String>,
    pub selected: usize,
    pub suggestions: Vec<Suggestion>,
    pub menu: cambium::MenuSession,
    pub new_tile: bool,
    pub page: Option<AddressPage>,
    pub web: Option<super::web_search::WebLane>,
    pub context: Option<ContextPalette>,
}

impl OmnibarState {
    pub fn command_query(&self) -> Option<&str> {
        let text = self.text.trim();
        if self.context.is_some() {
            Some(text)
        } else {
            text.strip_prefix('>')
        }
    }
}
