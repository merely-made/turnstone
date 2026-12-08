// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Lua command packs in desktop Turnstone (command packs CP4; D11, D13 to D15).
//!
//! One registry holds every installed pack. The action catalog reads the
//! commands scoped to the `"app"` target; a pack's run yields requests that
//! the app dispatches through its ordinary action path, never effects of its
//! own. The browser build does not compile this module.
//!
//! The pack host itself (install list, levels, refusal history) is
//! Graphshell's `command_packs::PackHost`, shared with Knot (Knot macro packs
//! D4); this module is the app's names for it.

use std::path::Path;

pub use command_packs::{Level, PACKS_DIR, PackHost, PackListing, PackRow};

/// The target name of the action catalog (`src/app/palette.rs`).
pub const APP_TARGET: &str = "app";
/// The command category of a pack row in the catalog.
pub const PACK_CATEGORY: &str = "pack";
/// The schema of the invocations a pack's run collects.
const SCHEMA: &str = "turnstone.pack/v1";

/// Turnstone's pack host over `data_root/command-packs`.
pub fn open(data_root: &Path) -> PackHost {
    PackHost::open(data_root, SCHEMA)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::{Path, PathBuf};

    pub(crate) fn copy_fixture(to: &Path) -> PathBuf {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/command-packs/demo-pack");
        let root = to.join("demo-pack");
        std::fs::create_dir_all(&root).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            std::fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
        }
        root
    }
}
