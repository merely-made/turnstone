use super::*;

pub(super) fn dispatch_primary_action_press(
    host: &mut impl PrimaryPressAdmissionHost,
    action: Action,
) {
    let foreign_capture = host.pointer_has_foreign_capture();
    host.pointer_retire_primary_pointers();
    if !foreign_capture {
        *host.pointer_state().2 = None;
    }
    host.pointer_press_action(action);
}
