// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Whether a key is a fixed chord this module claims before the focused
/// surface sees it: find and page zoom. The browser chords are configured
/// and asked separately.
pub(super) fn is_claimed_ctrl_chord(key: &WinitKey) -> bool {
    matches!(key, WinitKey::Character(value)
        if value.eq_ignore_ascii_case("f")
            || PageZoomChord::for_character(value).is_some())
}
