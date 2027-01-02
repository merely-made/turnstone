use super::*;

pub(super) fn shared_label(action: &Action) -> Option<&'static str> {
    #[cfg(feature = "authoring")]
    if matches!(action, Action::ClipAndLink) { return Some(crate::app::notebook::LINK.label); }
    #[cfg(feature = "authoring")]
    if let Action::ClipToNotebook { choose } = action {
        return Some(crate::app::notebook::operation(*choose).label);
    }
    shared_command_id(action).and_then(cambium::catalogue::label)
}
