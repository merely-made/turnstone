use super::*;

pub(in super::super) fn reject_primary_modal_press(host: &mut impl PrimaryPointerHost) -> bool {
    if !host.pointer_user_agent_decision_open() {
        return false;
    }
    let foreign_capture = host.pointer_has_foreign_capture();
    host.pointer_cancel_primary_content();
    if !foreign_capture {
        *host.pointer_state().2 = None;
    }
    true
}
