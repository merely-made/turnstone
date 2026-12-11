// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Turnstone's control stylesheets and their tokens.
//!
//! Every colour, font and size in the chrome, Cambium-host and Knot sheets is
//! a control token, `--turnstone-<control>-<part>`, listed as data in
//! [`CONTROL_SHEETS`]. Set a token on any ancestor to override it; unset, it
//! follows the Tabard theme value, then the literal the sheet used before.
//! The model, the rule and the build step are Graphshell's `control-tokens`
//! crate; `build.rs` runs them over these sheets and refuses a raw colour or
//! size. The design is in Graphshell's
//! `design_docs/cambium_docs/technical_architecture/control-tokens.md`.
//!
//! The role rules in `ui/chrome_sheet.rs` and `ui/cambium_sheet.rs` are built
//! at run time and are not control sheets.

use control_tokens::control_tokens;
pub use control_tokens::{ControlSheet, ControlToken, ControlTokenKind};

include!("control_sheets/sheets.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_token_is_named_once_and_carries_the_turnstone_prefix() {
        let mut seen = std::collections::BTreeSet::new();
        for sheet in CONTROL_SHEETS {
            assert_eq!(sheet.prefix, TURNSTONE_PREFIX);
            for token in sheet.tokens {
                assert!(seen.insert(token.name), "{} is declared twice", token.name);
            }
        }
        assert_eq!(seen.len(), 207);
    }
}
