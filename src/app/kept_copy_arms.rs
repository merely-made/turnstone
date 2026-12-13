// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0
//! Kept copies (synthesis plan D57): a resident pane's kept page, held for the
//! session and opened at its own internal address.

use super::App;
use crate::resident_graph::KeptCopy;

impl App {
    /// Hold `copy` for the session. Returns the internal address to open: the
    /// ordinary open path then mounts it in a Read tile and fetches nothing.
    pub(crate) fn hold_kept_copy(&mut self, copy: KeptCopy) -> Result<String, String> {
        self.kept_copies.hold(copy)
    }

    pub(crate) fn refuse_kept_copy(&mut self, reason: String) {
        self.events
            .push(crate::observe::AppEvent::AffordanceUnavailable {
                what: "kept-copy",
                target: reason,
            });
    }
}

#[cfg(test)]
#[path = "kept_copy_arms_tests.rs"]
mod tests;
