pub mod application;
pub mod browser;
pub mod chrome_layout;
pub mod controls;
pub mod current_page;
#[cfg(target_arch = "wasm32")]
pub mod document_parts;
mod pane;
pub mod panes;
mod surface;

#[cfg(not(target_arch = "wasm32"))]
include!("desktop.rs");
