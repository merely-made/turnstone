fn main() {
    println!("cargo:rerun-if-changed=src/control_sheets");
    {
        let source = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir")).join("src");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("out dir"));
        control_tokens::build_sheets(&source, &out, sheets::CONTROL_SHEETS);
    }
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_SCRIPTED_WEBGL").is_some()
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=turnstone=/STACK:16777216");
    }
}

#[allow(dead_code)]
mod sheets {
    use control_tokens::{ControlSheet, control_tokens};
    include!("src/control_sheets/sheets.rs");
}
