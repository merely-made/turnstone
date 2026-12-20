use super::*;

#[cfg(target_os = "macos")]
pub(super) fn main() {
    if let Err(e) = native::run() {
        eprintln!("CUE RECEIVING FAILED: {e}");
        std::process::exit(1);
    }
}
