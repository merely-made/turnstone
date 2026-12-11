// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The knot authoring pane's stylesheet. Its colours and sizes are control
/// tokens, `--turnstone-<control>-<part>`, listed in `control_sheets/knot.rs`
/// and expanded by the build script.
pub(crate) const KNOT_SHEET: &str = include_str!(concat!(env!("OUT_DIR"), "/knot_authoring/knot.css"));
