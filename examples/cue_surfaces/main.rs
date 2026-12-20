use super::*;

#[cfg(not(target_os = "macos"))]
pub(super) fn main() {
    eprintln!("The concrete native receiver currently requires macOS/Metal");
    std::process::exit(2);
}
