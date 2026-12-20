use super::*;

pub(super) fn shared_label(action: &Action) -> Option<&'static str> {
    shared_command_id(action).and_then(cambium::catalogue::label)
}
