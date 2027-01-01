use super::*;

pub(in super::super) fn retire_outer_capture(
    capture: &mut Option<OuterCapture>,
    window: u64,
) -> bool {
    let owned = capture.as_ref().is_some_and(|capture| match capture {
        OuterCapture::Activity { .. } => window == 0,
        OuterCapture::Float { slot, .. }
        | OuterCapture::Tab { slot, .. }
        | OuterCapture::Divider { slot, .. } => *slot as u64 == window,
    });
    if owned {
        *capture = None;
    }
    owned
}

#[test]
fn a_rail_drag_is_cancelled_by_its_own_window_only() {
    let mut capture = Some(OuterCapture::Activity {
        role: crate::panes::kind::ROSTER.into(),
        start: (12., 42.),
        dragged: true,
        size: (1280, 720),
        session: uuid::Uuid::nil(),
        appearance: Default::default(),
    });
    assert!(!retire_outer_capture(&mut capture, 1));
    assert!(retire_outer_capture(&mut capture, 0));
    assert!(capture.is_none());
    assert!(!retire_outer_capture(&mut capture, 0));
}
