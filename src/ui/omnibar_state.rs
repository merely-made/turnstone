// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The node whose address the address line edits, and the focus it opened
/// from, which a committed address gives back (D27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddressPage {
    pub node: uuid::Uuid,
    pub focus: crate::surface::FocusTarget,
}

/// The small palette a right-click opens at the pointer (D21).
#[derive(Clone, Debug, PartialEq)]
pub struct ContextPalette {
    /// Where it opened, in window pixels.
    pub at: (f32, f32),
    /// The focus it opened from, which closing gives back.
    pub focus: crate::surface::FocusTarget,
    /// The link under the pointer: the page it is on, and its address.
    pub link: Option<(uuid::Uuid, String)>,
}

/// The omnibar's state, owned by [`crate::app::App`].
#[derive(Clone, Default, PartialEq)]
pub struct OmnibarState {
    pub open: bool,
    /// What this line captures (default: the address/action lanes).
    pub mode: OmnibarMode,
    pub text: String,
    /// The caret's byte offset into `text` (always on a char boundary).
    pub cursor: usize,
    /// The whole text is selected: the next edit replaces it and a caret
    /// move drops into it (D23). Set when the line opens holding an address.
    pub all_selected: bool,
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
    /// The page the pill named when the address line opened. A committed
    /// address replaces that page in its own node (`Ctrl+L`).
    pub page: Option<AddressPage>,
    /// Plain-text Enter for the focus the address line opened from (D18).
    /// `None` on a line that is not the address line, which offers no web row.
    pub web: Option<super::web_search::WebLane>,
    /// Set while the line is the pointer palette, whose whole text is the
    /// command query.
    pub context: Option<ContextPalette>,
}

impl OmnibarState {
    /// The command lane's query: the whole line in the pointer palette, the
    /// text after `>` anywhere else.
    pub fn command_query(&self) -> Option<&str> {
        let text = self.text.trim();
        if self.context.is_some() {
            Some(text)
        } else {
            text.strip_prefix('>')
        }
    }
}
