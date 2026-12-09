// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::ask::AskAction;

impl Shell {
    /// The Ask action a key means while an Ask holds the keys, or `None` for
    /// a key the Ask leaves to everything else (chords, function keys).
    pub(in super::super) fn ask_key(&self, key: &WinitKey) -> Option<AskAction> {
        // Tab moves between the controls of a web decision; any other kind
        // leaves it to the rest of the shell.
        if matches!(key, WinitKey::Named(WinitNamedKey::Tab))
            && !self.ctrl
            && !self.alt
            && self
                .app
                .asks
                .focused()
                .is_some_and(|ask| ask.kind.decision().is_some())
        {
            return Some(AskAction::Step(self.shift));
        }
        ask_key(key, self.ctrl, self.alt, self.meta)
    }
}

fn ask_key(key: &WinitKey, ctrl: bool, alt: bool, meta: bool) -> Option<AskAction> {
    match key {
        WinitKey::Named(WinitNamedKey::Escape) => Some(AskAction::Reject),
        WinitKey::Named(WinitNamedKey::Enter) => Some(AskAction::Commit),
        WinitKey::Named(WinitNamedKey::Backspace) => Some(AskAction::Backspace),
        WinitKey::Named(WinitNamedKey::Delete) => Some(AskAction::Delete),
        WinitKey::Named(WinitNamedKey::ArrowLeft) if !ctrl && !alt => Some(AskAction::Caret(-1)),
        WinitKey::Named(WinitNamedKey::ArrowRight) if !ctrl && !alt => Some(AskAction::Caret(1)),
        WinitKey::Named(WinitNamedKey::Home) => Some(AskAction::Home),
        WinitKey::Named(WinitNamedKey::End) => Some(AskAction::End),
        WinitKey::Character(text) if !ctrl && !alt && !meta => {
            Some(AskAction::Insert(text.to_string()))
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ask_takes_editing_keys_and_leaves_chords_alone() {
        let escape = WinitKey::Named(WinitNamedKey::Escape);
        assert_eq!(
            ask_key(&escape, false, false, false),
            Some(AskAction::Reject)
        );
        let enter = WinitKey::Named(WinitNamedKey::Enter);
        assert_eq!(
            ask_key(&enter, false, false, false),
            Some(AskAction::Commit)
        );
        let l = WinitKey::Character("l".into());
        assert_eq!(
            ask_key(&l, false, false, false),
            Some(AskAction::Insert("l".into()))
        );
        // Ctrl+L and Ctrl+K belong to the address line (D35).
        assert_eq!(ask_key(&l, true, false, false), None);
        let tab = WinitKey::Named(WinitNamedKey::Tab);
        assert_eq!(ask_key(&tab, false, false, false), None);
    }
}
