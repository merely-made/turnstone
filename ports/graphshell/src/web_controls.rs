//! Browser adapters for the shared control definitions and retained editors.
//! The reader-only graph viewer never links these modules.
pub(crate) use turnstone::controls::*;
#[allow(dead_code)]
#[path = "../../../src/shell_services/browser_chords.rs"]
pub(crate) mod chords;
#[path = "../../../src/controls/deck.rs"]
pub(crate) mod deck;
#[path = "../../../src/controls/paint.rs"]
pub(crate) mod paint;
#[path = "web_tree/personal/store.rs"]
pub(crate) mod personal;
#[path = "../../../src/controls/script_definition.rs"]
pub(crate) mod scripts;
