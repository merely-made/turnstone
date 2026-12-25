use super::*;
use crate::shell_services::{BrowserCommand, ChordKey, KeyChord, NamedChordKey};

const FUNCTION_KEYS: [WinitNamedKey; 12] = [
    WinitNamedKey::F1,
    WinitNamedKey::F2,
    WinitNamedKey::F3,
    WinitNamedKey::F4,
    WinitNamedKey::F5,
    WinitNamedKey::F6,
    WinitNamedKey::F7,
    WinitNamedKey::F8,
    WinitNamedKey::F9,
    WinitNamedKey::F10,
    WinitNamedKey::F11,
    WinitNamedKey::F12,
];

pub(super) fn key_chord(key: &WinitKey, ctrl: bool, alt: bool, shift: bool) -> Option<KeyChord> {
    let key = match key {
        WinitKey::Character(value) => {
            let mut chars = value.chars();
            let only = chars.next().filter(|_| chars.next().is_none())?;
            ChordKey::Char(only.to_ascii_lowercase())
        },
        WinitKey::Named(named) => ChordKey::Named(match named {
            WinitNamedKey::ArrowLeft => NamedChordKey::Left,
            WinitNamedKey::ArrowRight => NamedChordKey::Right,
            WinitNamedKey::ArrowUp => NamedChordKey::Up,
            WinitNamedKey::ArrowDown => NamedChordKey::Down,
            WinitNamedKey::Tab => NamedChordKey::Tab,
            WinitNamedKey::Home => NamedChordKey::Home,
            WinitNamedKey::End => NamedChordKey::End,
            WinitNamedKey::PageUp => NamedChordKey::PageUp,
            WinitNamedKey::PageDown => NamedChordKey::PageDown,
            WinitNamedKey::Insert => NamedChordKey::Insert,
            WinitNamedKey::Delete => NamedChordKey::Delete,
            WinitNamedKey::Escape => NamedChordKey::Escape,
            other => {
                let at = FUNCTION_KEYS.iter().position(|function| function == other)?;
                NamedChordKey::F(u8::try_from(at + 1).ok()?)
            },
        }),
        _ => return None,
    };
    Some(KeyChord {
        key,
        ctrl,
        alt,
        shift,
    })
}

impl Shell {
    pub(in super::super) fn browser_command(&self, key: &WinitKey) -> Option<BrowserCommand> {
        let chord = key_chord(key, self.ctrl, self.alt, self.shift)?;
        self.app.shell_chrome_config().browser_chords.command_for(chord)
    }

    pub(super) fn chord_action(&self, command: BrowserCommand) -> Option<Action> {
        use crate::panes::{PaneKindId, kind};
        Some(match command {
            BrowserCommand::Address => Action::OmnibarOpen { command: false },
            BrowserCommand::Commands => Action::OmnibarOpen { command: true },
            BrowserCommand::Reload => Action::Reload,
            BrowserCommand::Back => Action::NavBack,
            BrowserCommand::Forward => Action::NavForward,
            BrowserCommand::NewTile => Action::NewTile,
            BrowserCommand::CloseTile => Action::CloseWorkbenchTile,
            BrowserCommand::NextTile => Action::NextTile,
            BrowserCommand::PreviousTile => Action::PreviousTile,
            BrowserCommand::NewWindow => Action::NewWindow,
            BrowserCommand::Keep => {
                let (member, _) = self.app.browser_command_target()?;
                Action::KeepNode { member }
            },
            BrowserCommand::Trail => Action::SummonPane(PaneKindId::new(kind::TRAIL)),
            BrowserCommand::Downloads => Action::ShowDownloads,
            BrowserCommand::ViewSource => Action::ViewSource,
        })
    }
}
