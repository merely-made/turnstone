// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use uuid::Uuid;

/// Where an Ask is shown and what it waits with.
///
/// `Window` sorts first, so a walk over the store's anchors meets a window's
/// Ask before any tile's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AskAnchor {
    /// Under the bar of one window: a prompt no tile owns (rename a session,
    /// a place question, a dropped file with no page behind it). The number
    /// is the window's chrome slot, 0 for the primary and a lens's ordinal
    /// plus one, the key the shell and the chrome already share. The Ask
    /// shows in the window that opened it (Claude's reading, not ruled).
    Window(usize),
    /// At the top of the tile showing this member.
    Tile(Uuid),
}

impl AskAnchor {
    /// The tile showing `member` while one is open, else `window`. A result
    /// whose tile has closed since it was asked for still reaches the person.
    pub fn for_member(
        member: Option<Uuid>,
        tile_open: impl Fn(Uuid) -> bool,
        window: usize,
    ) -> Self {
        match member {
            Some(member) if tile_open(member) => Self::Tile(member),
            _ => Self::Window(window),
        }
    }

    /// The member whose tile this is anchored to.
    pub const fn member(self) -> Option<Uuid> {
        match self {
            Self::Tile(member) => Some(member),
            Self::Window(_) => None,
        }
    }

    /// The window this is anchored to, when it is a window Ask.
    pub const fn window(self) -> Option<usize> {
        match self {
            Self::Window(window) => Some(window),
            Self::Tile(_) => None,
        }
    }
}
