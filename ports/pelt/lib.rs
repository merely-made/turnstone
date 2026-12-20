#[cfg(feature = "viewer-engine")]
mod viewer;

pub const VERSION: &str = concat!("Pelt ", env!("CARGO_PKG_VERSION"));

pub use pelt_core::{PeltClock, PeltController, PeltControllerConfig, PeltHostEffect};

pub fn main() {
    #[cfg(feature = "viewer-engine")]
    viewer::main();

    #[cfg(not(feature = "viewer-engine"))]
    {
        eprintln!(
            "pelt was built without an engine feature; enable viewer-engine or viewer-netrender"
        );
        std::process::exit(2);
    }
}
