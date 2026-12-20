use super::*;

pub(super) fn keyboard(code: u32, text: Option<&str>) -> PeltInput {
    PeltInput::Keyboard(KeyboardEvent {
        key_code: code,
        scan_code: 0,
        modifiers: Default::default(),
        pressed: true,
        text: text.map(str::to_owned),
    })
}
