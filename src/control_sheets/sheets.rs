// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Every control stylesheet of this crate. The build script includes this file
// too, so it names only `control_tokens` items. To add a sheet: put its
// `.css` under `src/`, its table beside these, and its constant in
// `CONTROL_SHEETS`.

/// The prefix of Turnstone's control tokens as custom properties.
pub const TURNSTONE_PREFIX: &str = "--turnstone-";

/// Variable prefixes from before control tokens. None of these sheets reads
/// or declares one.
pub const LEGACY_PREFIXES: [&str; 0] = [];

/// Selectors whose corner radii draw a mark and are not design decisions.
pub const DRAWN_SELECTORS: [&str; 0] = [];

/// Selectors whose padding, gap and minimum height Rust code lays out with.
/// `.tablist` is the strip `TABLIST_HEIGHT` accounts for, and `.tab` (also
/// matching `.tab.selected`) is what fills it. The omnibar card's row budget
/// (`ROW_TEXT_BUDGET`, `ordinary_chrome_row_metrics`) is worked out from the
/// card's and its rows' padding, so those stay as written.
pub const MEASURED_SELECTORS: [&str; 8] = [
    ".tablist",
    ".tab",
    ".omni",
    ".omni-input",
    ".omni-row",
    ".omni-row-sel",
    ".omni-row-muted",
    ".omni-keep",
];

include!("chrome.rs");
include!("cambium_host.rs");
include!("knot.rs");

/// Every control stylesheet of this crate.
pub const CONTROL_SHEETS: &[&ControlSheet] = &[&CHROME, &CAMBIUM_HOST, &KNOT];
