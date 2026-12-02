// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// A browser chord, the same from Map, a page and a pane (synthesis plan D12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BrowserChord {
    Address,
    Commands,
    Reload,
    Back,
    Forward,
    NewTile,
    CloseTile,
    NextTile,
    PreviousTile,
    NewWindow,
    Keep,
    Trail,
    Downloads,
}

impl BrowserChord {
    pub(super) fn for_key(key: &WinitKey, ctrl: bool, alt: bool, shift: bool) -> Option<Self> {
        match key {
            WinitKey::Named(WinitNamedKey::ArrowLeft) if alt => Some(Self::Back),
            WinitKey::Named(WinitNamedKey::ArrowRight) if alt => Some(Self::Forward),
            WinitKey::Named(WinitNamedKey::F5) => Some(Self::Reload),
            WinitKey::Named(WinitNamedKey::Tab) if ctrl && shift => Some(Self::PreviousTile),
            WinitKey::Named(WinitNamedKey::Tab) if ctrl => Some(Self::NextTile),
            // Ctrl+Alt is AltGr on Windows, and Ctrl+Shift+T reopens a tile.
            WinitKey::Character(value) if ctrl && !alt && !shift => {
                Some(match value.to_ascii_lowercase().as_str() {
                    "l" => Self::Address,
                    "k" => Self::Commands,
                    "r" => Self::Reload,
                    "t" => Self::NewTile,
                    "w" => Self::CloseTile,
                    "n" => Self::NewWindow,
                    "d" => Self::Keep,
                    "h" => Self::Trail,
                    "j" => Self::Downloads,
                    _ => return None,
                })
            },
            _ => None,
        }
    }
}

impl Shell {
    /// What a chord runs now. `Keep` has nothing to run without a page.
    pub(super) fn chord_action(&self, chord: BrowserChord) -> Option<Action> {
        use crate::panes::{PaneKindId, kind};
        Some(match chord {
            BrowserChord::Address => Action::OmnibarOpen { command: false },
            BrowserChord::Commands => Action::OmnibarOpen { command: true },
            BrowserChord::Reload => Action::Reload,
            BrowserChord::Back => Action::NavBack,
            BrowserChord::Forward => Action::NavForward,
            BrowserChord::NewTile => Action::NewTile,
            BrowserChord::CloseTile => Action::CloseWorkbenchTile,
            BrowserChord::NextTile => Action::NextTile,
            BrowserChord::PreviousTile => Action::PreviousTile,
            BrowserChord::NewWindow => Action::NewWindow,
            BrowserChord::Keep => {
                let (member, _) = self.app.browser_command_target()?;
                Action::KeepNode { member }
            },
            BrowserChord::Trail => Action::SummonPane(PaneKindId::new(kind::TRAIL)),
            // Downloads are a section of Overview until they have their own place (D15).
            BrowserChord::Downloads => Action::SummonPane(PaneKindId::new(kind::GLOSS)),
        })
    }
}
