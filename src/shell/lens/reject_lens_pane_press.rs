use super::*;

pub(in super::super) fn reject_lens_pane_press(host: &mut impl LensPanePointerHost) -> bool {
    let Some(admitted) = host.lens_pane_admission() else {
        return false;
    };
    if !host.lens_pane_admission_current(admitted) {
        host.lens_cancel_stale_admission();
    }
    true
}
