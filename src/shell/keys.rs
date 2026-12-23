use super::NodeSurfaces;
use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamedKey};

use inker::SessionScrollKey;

use crate::action::Action;

use super::Shell;

#[derive(Clone, Copy)]
enum PageZoomChord {
    In,
    Out,
    Reset,
}

#[cfg(test)]
#[path = "keys/tests.rs"]
mod tests;

#[path = "keys/key_stroke.rs"]
mod key_stroke;
pub(super) use key_stroke::KeyStroke;
#[path = "keys/is_claimed_ctrl_chord.rs"]
mod is_claimed_ctrl_chord;
#[path = "keys/page_zoom_chord_for_character.rs"]
mod page_zoom_chord_for_character;
use is_claimed_ctrl_chord::is_claimed_ctrl_chord;
#[path = "keys/content_scroll_key.rs"]
mod content_scroll_key;
use content_scroll_key::content_scroll_key;
#[path = "keys/browser_chord.rs"]
mod browser_chord;
#[path = "keys/canvas_shortcut_action.rs"]
mod canvas_shortcut_action;
#[path = "keys/shell_cambium_key.rs"]
mod shell_cambium_key;
#[path = "keys/shell_on_key_in_window.rs"]
mod shell_on_key_in_window;
use canvas_shortcut_action::canvas_shortcut_action;
#[path = "keys/windows_virtual_key.rs"]
mod windows_virtual_key;
use windows_virtual_key::windows_virtual_key;
