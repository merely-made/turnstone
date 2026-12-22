pub mod application;
pub mod browser;
pub mod chrome_layout;
pub mod current_page;
mod pane;
pub mod panes;
mod surface;

#[cfg(not(target_arch = "wasm32"))]
include!("desktop.rs");
