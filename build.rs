// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

fn main() {
    println!("cargo:rerun-if-changed=src/control_sheets");
    {
        let source = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir")).join("src");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("out dir"));
        control_tokens::build_sheets(&source, &out, sheets::CONTROL_SHEETS);
    }
    println!("cargo:rerun-if-changed=build.rs");
    // Scripted engines evaluate on the window thread. Match Ortet's stack
    // reserve for debug builds on Windows, where the default is 1 MiB.
    if std::env::var_os("CARGO_FEATURE_SCRIPTED_WEBGL").is_some()
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=turnstone=/STACK:16777216");
    }
}

// Turnstone's control stylesheets: check them against the control-token rule
// and write their expanded form, where each `var(--turnstone-<name>)` carries
// its theme default from the sheet's token table.
#[allow(dead_code)]
mod sheets {
    use control_tokens::{ControlSheet, control_tokens};
    include!("src/control_sheets/sheets.rs");
}
