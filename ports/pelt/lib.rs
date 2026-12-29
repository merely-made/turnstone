#[cfg(feature = "viewer-engine")]
mod viewer;

#[cfg(feature = "gemini")]
pub mod gemini;

pub const VERSION: &str = concat!("Pelt ", env!("CARGO_PKG_VERSION"));

pub use pelt_core::{PeltClock, PeltController, PeltControllerConfig, PeltHostEffect};

pub fn main() {
    #[cfg(feature = "viewer-engine")]
    viewer::main();

    #[cfg(all(feature = "gemini", not(feature = "viewer-engine")))]
    if let Err(error) = gemini::run() {
        eprintln!("pelt: {error}");
        std::process::exit(2);
    }

    #[cfg(not(any(feature = "viewer-engine", feature = "gemini")))]
    {
        eprintln!(
            "pelt was built without an engine feature; enable viewer-engine or viewer-netrender"
        );
        std::process::exit(2);
    }
}
