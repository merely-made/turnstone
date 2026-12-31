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
    pub link: Option<crate::page_askers::ContentLink>,
}

#[derive(Clone, Default, PartialEq)]
pub struct OmnibarState {
    pub(crate) navigation_origin:Option<crate::controls::personal::Origin>,
    pub open: bool,
    pub mode: OmnibarMode,
    pub input: cambium::TextInput,
    pub unedited: bool,
    pub selected: usize,
    pub suggestions: Vec<Suggestion>,
    pub menu: cambium::MenuSession,
    pub new_tile: bool,
    pub page: Option<AddressPage>,
    pub web: Option<super::web_search::WebLane>,
    pub context: Option<ContextPalette>,
}

impl OmnibarState {
    pub fn text(&self) -> &str {
        self.input.text()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.input = cambium::TextInput::new(text);
        self.unedited = false;
    }

    pub fn hold_address(&mut self, address: String) {
        self.set_text(address);
        self.input.select_all();
        self.unedited = true;
    }

    pub fn edit(&mut self, command: cambium::TextCommand) -> bool {
        let before = self.text().to_owned();
        self.input.apply(command);
        let edited = self.text() != before;
        if edited {
            self.unedited = false;
            self.selected = 0;
        }
        edited
    }

    pub fn command_query(&self) -> Option<&str> {
        let text = self.text().trim();
        if self.context.is_some() {
            Some(text)
        } else {
            text.strip_prefix('>')
        }
    }
}
