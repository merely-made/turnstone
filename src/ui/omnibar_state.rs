// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The omnibar's state, owned by [`crate::app::App`].
#[derive(Clone, Default, PartialEq)]
pub struct OmnibarState {
    pub open: bool,
    /// What this line captures (default: the address/action lanes).
    pub mode: OmnibarMode,
    pub text: String,
    /// The caret's byte offset into `text` (always on a char boundary).
    pub cursor: usize,
    /// In-flight IME composition, shown at the caret but not part of `text`.
    /// Ephemeral by the gesture law: only the IME's commit becomes an Action
    /// ([`crate::action::Action::OmnibarInsert`]); the shell sets this
    /// directly.
    pub preedit: Option<String>,
    /// Index into `suggestions` of the highlighted row.
    pub selected: usize,
    pub suggestions: Vec<Suggestion>,
    /// The `>` lane's palette state, read through Cambium's menu session
    /// (SE48): its query, the highlighted command, and whether it was
    /// expanded to every command ("All commands…"). It starts over when the
    /// omnibar closes.
    pub menu: cambium::MenuSession,
    /// A committed address opens its own tile, whatever holds focus (`Ctrl+T`).
    pub new_tile: bool,
    /// The page that held focus when the address line opened. A committed
    /// address replaces that page in its own node (`Ctrl+L`).
    pub page: Option<crate::surface::FocusTarget>,
}
