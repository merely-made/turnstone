#[cfg(target_os = "macos")]
#[path = "cue_surfaces/native.rs"]
mod native;

#[path = "cue_surfaces/main.rs"]
#[cfg(not(target_os = "macos"))]
mod main;
#[cfg(not(target_os = "macos"))]
use main::main;
#[path = "cue_surfaces/main_2.rs"]
#[cfg(target_os = "macos")]
mod main_2;
#[cfg(target_os = "macos")]
use main_2::main;
