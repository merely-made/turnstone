pub mod application;
pub mod browser;
pub mod chrome_layout;

#[cfg(not(target_arch = "wasm32"))]
include!("desktop.rs");
