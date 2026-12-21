pub mod application;
pub mod browser;
pub mod chrome_layout;
mod pane;
pub mod panes;
mod surface;

#[cfg(not(target_arch = "wasm32"))]
include!("desktop.rs");
