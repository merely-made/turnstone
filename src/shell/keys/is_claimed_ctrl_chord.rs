use super::*;

pub(super) fn is_claimed_ctrl_chord(key: &WinitKey) -> bool {
    matches!(key, WinitKey::Character(value)
        if value.eq_ignore_ascii_case("f")
            || PageZoomChord::for_character(value).is_some())
}
