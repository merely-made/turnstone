// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Asks (synthesis D35, D36, D38): a prompt that waits on a person's answer,
//! anchored to the tile that asked or to the window.
//!
//! An Ask belongs to its anchor, not to the address line. Opening the Omnibar
//! or pressing Escape somewhere else leaves it pending; Escape rejects it only
//! while it holds focus, and closing its tile rejects it (D35). Several Asks
//! on one anchor wait first in, first out.
//!
//! This module holds the data: what is being asked ([`AskKind`]), where it is
//! anchored ([`AskAnchor`]), the line a person types into ([`AskLine`]), and
//! the per-anchor queues ([`AskStore`]). The app decides what an answer or a
//! rejection does; the store only says which Ask it was.

mod action;
mod anchor;
mod band;
mod decision;
mod kind;
mod line;
mod prompt;
mod store;
#[cfg(test)]
mod tests;

pub use action::AskAction;
pub use anchor::AskAnchor;
pub use band::{AskBand, AskButton, AskField};
pub use decision::{DecisionAsk, DecisionControl};
pub use kind::{AskKind, AskRejection};
pub use line::AskLine;
pub use store::{Ask, AskId, AskStore};
