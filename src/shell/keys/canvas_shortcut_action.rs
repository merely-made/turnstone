// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Map's own plain-key bindings, read after the browser chords.
pub(super) fn canvas_shortcut_action(key: &WinitKey, ctrl: bool) -> Option<Action> {
    match key {
        WinitKey::Character(text) if text.as_str() == " " => Some(Action::ReseedLayout),
        // Delete forgets the focused node (recoverable from the Trail's
        // Removed section).
        WinitKey::Named(WinitNamedKey::Delete) => Some(Action::DeleteFocusedNode),
        WinitKey::Character(_) if ctrl => None,
        WinitKey::Character(s) => match s.as_str() {
            // Plain-key summons beside the Ctrl chords: `/` (the
            // quick-switcher convention) and `>` straight into the
            // actions lane. Chord-free, so synthesized-input drivers
            // can't lose the modifier race either.
            "/" => Some(Action::OmnibarOpen { command: false }),
            ">" => Some(Action::OmnibarOpen { command: true }),
            "i" => Some(Action::ToggleIsometric),
            "q" => Some(Action::OrbitBy(-0.15)),
            "e" => Some(Action::OrbitBy(0.15)),
            "[" => Some(Action::TiltBy(-0.05)),
            "]" => Some(Action::TiltBy(0.05)),
            "h" => Some(Action::ToggleHeightByDegree),
            _ => None,
        },
        _ => None,
    }
}
