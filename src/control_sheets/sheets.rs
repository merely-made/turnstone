pub const TURNSTONE_PREFIX: &str = "--turnstone-";

pub const LEGACY_PREFIXES: [&str; 0] = [];

pub const DRAWN_SELECTORS: [&str; 0] = [];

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

pub const CONTROL_SHEETS: &[&ControlSheet] = &[&CHROME, &CAMBIUM_HOST, &KNOT];
