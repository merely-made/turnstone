fn main() {
    // Only the desktop application keeps validation history. The separate
    // web workspace resolves its own graph and may not have a desktop lock.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        validation_engine();
    }
    println!("cargo:rerun-if-changed=src/control_sheets");
    {
        let source =
            std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"))
                .join("src");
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

// Use the resolved supplier commits, not the application marketing version.
fn validation_engine() {
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-env-changed=TURNSTONE_VALIDATION_BUILD");
    let lock = std::fs::read_to_string("Cargo.lock").expect("resolved dependencies");
    let mut versions = Vec::new();
    for package in lock.split("[[package]]") {
        let field = |name: &str| {
            package
                .lines()
                .find_map(|line| line.strip_prefix(name))
                .map(|value| value.trim_matches('"'))
        };
        let Some(name @ ("mere" | "shacl" | "spareval" | "shex_validation" | "graphshell-host")) =
            field("name = ")
        else {
            continue;
        };
        let source = field("source = ")
            .and_then(|line| line.rsplit_once('#'))
            .map(|(_, id)| id)
            .unwrap_or("local");
        versions.push(format!("{name}:{source}"));
    }
    if let Ok(build) = std::env::var("TURNSTONE_VALIDATION_BUILD") {
        versions.push(format!("sources:{build}"));
    }
    versions.push(format!("resolution:{}", blake3::hash(lock.as_bytes())));
    println!("cargo:rustc-env=VALIDATION_BUILD={}", versions.join(" "));
}
