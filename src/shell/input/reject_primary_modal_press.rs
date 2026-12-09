// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The actual primary UA admission gate, after chrome has offered the press.
/// A press on the page of a tile that has an Ask is held back (D35); a press
/// anywhere else is not. Retire primary content custody before clearing its
/// shell mirror.
pub(in super::super) fn reject_primary_modal_press(
    host: &mut impl PrimaryPointerHost,
    position: (f32, f32),
) -> bool {
    if !host.pointer_ask_holds_press(position) {
        return false;
    }
    let foreign_capture = host.pointer_has_foreign_capture();
    host.pointer_cancel_primary_content();
    if !foreign_capture {
        *host.pointer_state().2 = None;
    }
    true
}
