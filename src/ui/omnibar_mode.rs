// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// What the omnibar is capturing: an address or command (`Address`), or one
/// of the recall lanes. Prompts are Asks (`crate::ask`), not modes (D36).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum OmnibarMode {
    #[default]
    Address,
    /// Search only the currently projected captured-page cache for this place.
    CapturedPages,
    CatalogueSites {subject:Option<u8>},
    /// Search private source captures attached in the current session.
    SavedSources,
    /// Filter the active place's local status observations. Still a mode:
    /// the Places view D36 names for it does not exist yet.
    PlaceStatus,
}
