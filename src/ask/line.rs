// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

/// The one line of text an Ask captures. Each Ask owns its own, so a
/// half-typed answer stays with its tile while another tile or the Omnibar
/// takes the keys.
///
/// `Debug` never prints the text: a line may hold a token or a password.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AskLine {
    text: String,
    /// The caret's byte offset into `text`, always on a char boundary.
    cursor: usize,
    /// In-flight IME composition, shown at the caret and not part of `text`.
    pub preedit: Option<String>,
}

impl std::fmt::Debug for AskLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AskLine")
            .field("chars", &self.text.chars().count())
            .field("cursor", &self.cursor)
            .field("preedit", &self.preedit.is_some())
            .finish()
    }
}

const BULLET: char = '\u{2022}';

impl AskLine {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Replace the line, caret at its end. Used to offer a suggested value.
    pub fn set(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.text.len();
        self.preedit = None;
    }

    /// The typed text, leaving the line empty for the next stage.
    pub fn take(&mut self) -> String {
        self.cursor = 0;
        self.preedit = None;
        std::mem::take(&mut self.text)
    }

    pub fn clear(&mut self) {
        self.take();
    }

    pub fn insert_str(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
        true
    }

    /// Delete the char before the caret.
    pub fn backspace(&mut self) -> bool {
        let Some(previous) = self.text[..self.cursor].chars().next_back() else {
            return false;
        };
        self.cursor -= previous.len_utf8();
        self.text.remove(self.cursor);
        true
    }

    /// Delete the char at the caret.
    pub fn delete(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }
        self.text.remove(self.cursor);
        true
    }

    pub fn move_left(&mut self) -> bool {
        let Some(previous) = self.text[..self.cursor].chars().next_back() else {
            return false;
        };
        self.cursor -= previous.len_utf8();
        true
    }

    pub fn move_right(&mut self) -> bool {
        let Some(next) = self.text[self.cursor..].chars().next() else {
            return false;
        };
        self.cursor += next.len_utf8();
        true
    }

    pub fn move_home(&mut self) -> bool {
        let moved = self.cursor != 0;
        self.cursor = 0;
        moved
    }

    pub fn move_end(&mut self) -> bool {
        let moved = self.cursor != self.text.len();
        self.cursor = self.text.len();
        moved
    }

    /// The line as chrome, accessibility and observation may show it: bullets
    /// in place of the text when `masked`.
    pub fn presented(&self, masked: bool) -> String {
        if masked {
            BULLET.to_string().repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    /// The caret's byte offset in [`Self::presented`]. A bullet is three
    /// bytes, so the private offset cannot be reused when masked.
    pub fn presented_cursor(&self, masked: bool) -> usize {
        if masked {
            self.text[..self.cursor].chars().count() * BULLET.len_utf8()
        } else {
            self.cursor
        }
    }

    pub fn presented_preedit(&self, masked: bool) -> Option<String> {
        self.preedit.as_ref().map(|preedit| {
            if masked {
                BULLET.to_string().repeat(preedit.chars().count())
            } else {
                preedit.clone()
            }
        })
    }
}
