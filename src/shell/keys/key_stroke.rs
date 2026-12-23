use super::*;

#[derive(Clone, Copy)]
pub(in super::super) struct KeyStroke<'a> {
    pub key: &'a WinitKey,
    pub text: Option<&'a str>,
    pub repeat: bool,
}

impl<'a> KeyStroke<'a> {
    pub(in super::super) fn new(key: &'a WinitKey) -> Self {
        Self {
            key,
            text: None,
            repeat: false,
        }
    }

    pub(in super::super) fn typed(self, modifiers: inker::SessionModifiers) -> Option<&'a str> {
        let typing = !modifiers.control
            && !modifiers.meta
            && (!modifiers.alt || cfg!(target_os = "macos"));
        let WinitKey::Character(character) = self.key else {
            return None;
        };
        let text = self.text.unwrap_or(character.as_str());
        (typing && !text.is_empty() && !text.chars().any(char::is_control)).then_some(text)
    }

    pub(in super::super) fn text_command(
        self,
        modifiers: inker::SessionModifiers,
    ) -> Option<cambium::TextCommand> {
        if let Some(text) = self.typed(modifiers) {
            return Some(cambium::TextCommand::Insert(text.to_owned()));
        }
        let event = cambium_winit::key_event_from_winit(
            self.key,
            cambium::Modifiers {
                shift: modifiers.shift,
                ctrl: modifiers.control,
                alt: modifiers.alt,
                meta: modifiers.meta,
            },
        )?;
        cambium::text_command_from_key(&event, cambium::TextFieldMode::SingleLine)
    }
}
