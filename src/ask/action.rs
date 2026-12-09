// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::AskAnchor;

/// What a person does to an Ask. Every variant but `Focus` acts on the Ask
/// that holds the keys and does nothing when none does (D35).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskAction {
    /// Give the keys to the Ask shown on this anchor.
    Focus(AskAnchor),
    /// Type into the focused Ask's line.
    Insert(String),
    Backspace,
    Delete,
    /// Move the caret one place left (-1) or right (1).
    Caret(i8),
    Home,
    End,
    /// Tab (false) or Shift+Tab (true): move the keys between the controls
    /// of a web decision.
    Step(bool),
    /// Enter: answer the focused Ask with its line.
    Commit,
    /// Escape: reject the focused Ask.
    Reject,
}
