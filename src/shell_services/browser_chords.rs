// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The browser chords as configuration: the conventional table is the default
//! and a person rebinds or unbinds each command (synthesis D12, D24, D29).
//! Platform-neutral; the shell's key adapter decodes a press into a
//! [`KeyChord`].

use std::collections::BTreeMap;
use std::fmt;

/// A command a browser chord runs, the same from Map, a page and a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserCommand {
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
    History,
    Downloads,
}

/// Each command's stored id, its Settings label and its shipped chords.
const COMMANDS: [(BrowserCommand, &str, &str, &str); 13] = [
    (BrowserCommand::Address, "browser.address", "Address line", "ctrl+l"),
    (BrowserCommand::Commands, "browser.commands", "Commands", "ctrl+k"),
    (BrowserCommand::Reload, "browser.reload", "Reload", "ctrl+r, f5"),
    (BrowserCommand::Back, "browser.back", "Back", "alt+left"),
    (BrowserCommand::Forward, "browser.forward", "Forward", "alt+right"),
    (BrowserCommand::NewTile, "browser.new_tile", "New tile", "ctrl+t"),
    (BrowserCommand::CloseTile, "browser.close_tile", "Close tile", "ctrl+w"),
    (BrowserCommand::NextTile, "browser.next_tile", "Next tile", "ctrl+tab"),
    (BrowserCommand::PreviousTile, "browser.previous_tile", "Previous tile", "ctrl+shift+tab"),
    (BrowserCommand::NewWindow, "browser.new_window", "New window", "ctrl+n"),
    (BrowserCommand::Keep, "browser.keep", "Keep page", "ctrl+d"),
    (BrowserCommand::History, "browser.history", "History", "ctrl+h"),
    (BrowserCommand::Downloads, "browser.downloads", "Downloads", "ctrl+j"),
];

/// Chords the shell keeps for itself, with what each one does.
const KEPT: [(&str, &str); 8] = [
    ("ctrl+f", "Find in page"),
    ("ctrl+shift+t", "Reopen tile"),
    ("f6", "Next region"),
    ("ctrl+f6", "Next region"),
    ("ctrl+=", "Zoom in"),
    ("ctrl+-", "Zoom out"),
    ("ctrl+0", "Reset zoom"),
    ("escape", "Close"),
];

impl BrowserCommand {
    pub fn all() -> impl Iterator<Item = Self> {
        COMMANDS.iter().map(|row| row.0)
    }

    fn row(self) -> &'static (Self, &'static str, &'static str, &'static str) {
        COMMANDS.iter().find(|row| row.0 == self).expect("every command has a row")
    }

    /// The id a person's chord is stored under.
    pub fn id(self) -> &'static str {
        self.row().1
    }

    pub fn label(self) -> &'static str {
        self.row().2
    }

    /// The shipped chords, as chord text.
    pub fn default_chords(self) -> &'static str {
        self.row().3
    }

    pub fn from_id(id: &str) -> Option<Self> {
        COMMANDS.iter().find(|row| row.1 == id).map(|row| row.0)
    }
}

/// A key outside the printable characters, by its chord-text name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedChordKey {
    Left,
    Right,
    Up,
    Down,
    Tab,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    Escape,
    /// A function key, `f1` upward.
    F(u8),
}

const NAMED: [(&str, NamedChordKey); 12] = [
    ("left", NamedChordKey::Left),
    ("right", NamedChordKey::Right),
    ("up", NamedChordKey::Up),
    ("down", NamedChordKey::Down),
    ("tab", NamedChordKey::Tab),
    ("home", NamedChordKey::Home),
    ("end", NamedChordKey::End),
    ("pageup", NamedChordKey::PageUp),
    ("pagedown", NamedChordKey::PageDown),
    ("insert", NamedChordKey::Insert),
    ("delete", NamedChordKey::Delete),
    ("escape", NamedChordKey::Escape),
];
const LAST_FUNCTION_KEY: u8 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordKey {
    /// A printable character, lowercase.
    Char(char),
    Named(NamedChordKey),
}

/// One key with its held modifiers. Matching is exact on all three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyChord {
    pub key: ChordKey,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyChord {
    /// Read chord text such as `ctrl+shift+tab`. A bare character is no
    /// chord: it would take the key from typing.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        let (modifiers, key) = match text.rsplit_once('+') {
            // `ctrl++` names the plus key itself.
            Some((rest, "")) => (rest.strip_suffix('+')?, "+"),
            Some((rest, key)) => (rest, key),
            None => ("", text.as_str()),
        };
        let mut chord = Self {
            key: Self::parse_key(key.trim())?,
            ctrl: false,
            alt: false,
            shift: false,
        };
        for modifier in modifiers.split('+').map(str::trim).filter(|part| !part.is_empty()) {
            match modifier {
                "ctrl" if !chord.ctrl => chord.ctrl = true,
                "alt" if !chord.alt => chord.alt = true,
                "shift" if !chord.shift => chord.shift = true,
                _ => return None,
            }
        }
        (chord.ctrl || chord.alt || matches!(chord.key, ChordKey::Named(_))).then_some(chord)
    }

    fn parse_key(key: &str) -> Option<ChordKey> {
        if let Some(named) = NAMED.iter().find(|row| row.0 == key) {
            return Some(ChordKey::Named(named.1));
        }
        if let Some(number) = key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            return (1..=LAST_FUNCTION_KEY)
                .contains(&number)
                .then_some(ChordKey::Named(NamedChordKey::F(number)));
        }
        let mut chars = key.chars();
        let only = chars.next().filter(|c| !c.is_whitespace() && *c != ',')?;
        chars.next().is_none().then_some(ChordKey::Char(only))
    }

    /// Read a comma-separated list. Empty text is the empty list: unbound.
    pub fn parse_list(text: &str) -> Option<Vec<Self>> {
        text.split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(Self::parse)
            .collect()
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [(self.ctrl, "ctrl+"), (self.alt, "alt+"), (self.shift, "shift+")] {
            if held {
                f.write_str(name)?;
            }
        }
        match self.key {
            ChordKey::Char(c) => write!(f, "{c}"),
            ChordKey::Named(NamedChordKey::F(n)) => write!(f, "f{n}"),
            ChordKey::Named(named) => {
                f.write_str(NAMED.iter().find(|row| row.1 == named).map_or("", |row| row.0))
            },
        }
    }
}

/// The chords each browser command answers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserChords(Vec<(BrowserCommand, Vec<KeyChord>)>);

impl Default for BrowserChords {
    fn default() -> Self {
        Self(
            COMMANDS
                .iter()
                .map(|row| (row.0, KeyChord::parse_list(row.3).unwrap_or_default()))
                .collect(),
        )
    }
}

impl BrowserChords {
    /// The shipped table with a person's stored chords laid over it. An entry
    /// that no longer reads, or names no command, leaves the default.
    pub fn with_stored(stored: &BTreeMap<String, String>) -> Self {
        let mut chords = Self::default();
        for (id, text) in stored {
            if let (Some(command), Some(list)) = (BrowserCommand::from_id(id), KeyChord::parse_list(text)) {
                chords.set(command, list);
            }
        }
        chords
    }

    pub fn set(&mut self, command: BrowserCommand, chords: Vec<KeyChord>) {
        if let Some(row) = self.0.iter_mut().find(|row| row.0 == command) {
            row.1 = chords;
        }
    }

    pub fn command_for(&self, chord: KeyChord) -> Option<BrowserCommand> {
        self.0.iter().find(|row| row.1.contains(&chord)).map(|row| row.0)
    }

    /// A command's chords as chord text, empty when unbound.
    pub fn text(&self, command: BrowserCommand) -> String {
        self.0
            .iter()
            .find(|row| row.0 == command)
            .map(|row| row.1.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
            .unwrap_or_default()
    }

    /// Why `chords` cannot go to `command`: another command or the shell
    /// already answers to one of them.
    pub fn refusal(&self, command: BrowserCommand, chords: &[KeyChord]) -> Option<String> {
        chords.iter().find_map(|chord| {
            let kept = KEPT
                .iter()
                .find(|row| KeyChord::parse(row.0) == Some(*chord))
                .map(|row| row.1);
            let held = self
                .command_for(*chord)
                .filter(|holder| *holder != command)
                .map(BrowserCommand::label);
            kept.or(held).map(|holder| format!("{chord} already runs {holder}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(text: &str) -> KeyChord {
        KeyChord::parse(text).unwrap()
    }

    #[test]
    fn chord_text_reads_and_writes_the_same() {
        for text in ["ctrl+l", "ctrl+shift+tab", "alt+left", "f5", "ctrl+alt+shift+f12", "ctrl++", "ctrl+-"] {
            assert_eq!(chord(text).to_string(), text);
        }
        assert_eq!(chord(" Ctrl + L "), chord("ctrl+l"));
        for bad in ["l", "shift+l", "ctrl+ctrl+l", "ctrl+", "hyper+l", "ctrl+lk", "f25", ""] {
            assert_eq!(KeyChord::parse(bad), None, "{bad:?}");
        }
        assert_eq!(KeyChord::parse_list(""), Some(Vec::new()));
        assert_eq!(KeyChord::parse_list("ctrl+r, f5"), Some(vec![chord("ctrl+r"), chord("f5")]));
        assert_eq!(KeyChord::parse_list("ctrl+r, nonsense"), None);
    }

    #[test]
    fn the_shipped_table_is_the_default_and_stored_chords_lie_over_it() {
        let chords = BrowserChords::default();
        for command in BrowserCommand::all() {
            assert_eq!(chords.text(command), command.default_chords());
            assert_eq!(BrowserCommand::from_id(command.id()), Some(command));
            assert_eq!(chords.refusal(command, &KeyChord::parse_list(command.default_chords()).unwrap()), None);
        }
        assert_eq!(chords.command_for(chord("f5")), Some(BrowserCommand::Reload));
        assert_eq!(chords.command_for(chord("ctrl+shift+l")), None, "modifiers match exactly");

        let stored = BTreeMap::from([
            ("browser.keep".to_string(), String::new()),
            ("browser.history".to_string(), "ctrl+y".to_string()),
            ("browser.reload".to_string(), "not a chord".to_string()),
            ("browser.gone".to_string(), "ctrl+g".to_string()),
        ]);
        let chords = BrowserChords::with_stored(&stored);
        assert_eq!(chords.command_for(chord("ctrl+d")), None, "unbound");
        assert_eq!(chords.command_for(chord("ctrl+y")), Some(BrowserCommand::History));
        assert_eq!(chords.command_for(chord("ctrl+h")), None);
        assert_eq!(chords.text(BrowserCommand::Reload), "ctrl+r, f5", "an unreadable entry leaves the default");
    }

    #[test]
    fn a_chord_another_command_or_the_shell_holds_is_refused() {
        let chords = BrowserChords::default();
        let refusal = |command, text: &str| chords.refusal(command, &[chord(text)]);
        assert_eq!(refusal(BrowserCommand::History, "ctrl+l").as_deref(), Some("ctrl+l already runs Address line"));
        assert_eq!(refusal(BrowserCommand::History, "ctrl+f").as_deref(), Some("ctrl+f already runs Find in page"));
        assert_eq!(refusal(BrowserCommand::History, "ctrl+y"), None);
        assert_eq!(refusal(BrowserCommand::Address, "ctrl+l"), None, "its own chord");
    }
}
