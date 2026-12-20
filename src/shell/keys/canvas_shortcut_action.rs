use super::*;

pub(super) fn canvas_shortcut_action(key: &WinitKey, ctrl: bool) -> Option<Action> {
    match key {
        WinitKey::Character(text) if text.as_str() == " " => Some(Action::ReseedLayout),
        WinitKey::Named(WinitNamedKey::Delete) => Some(Action::DeleteFocusedNode),
        WinitKey::Character(_) if ctrl => None,
        WinitKey::Character(s) => match s.as_str() {
            "/" => Some(Action::OmnibarOpen { command: false }),
            ">" => Some(Action::OmnibarOpen { command: true }),
            "i" => Some(Action::ToggleIsometric),
            "q" => Some(Action::OrbitBy(-0.15)),
            "e" => Some(Action::OrbitBy(0.15)),
            "[" => Some(Action::TiltBy(-0.05)),
            "]" => Some(Action::TiltBy(0.05)),
            "h" => Some(Action::ToggleHeightByDegree),
            _ => None,
        },
        _ => None,
    }
}
