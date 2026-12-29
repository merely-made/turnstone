use super::*;

fn shortfall(line_binding_exceeded: bool) -> RasterizeFailure {
    RasterizeFailure::ProviderError(Arc::new(netrender::VelloError::AllocationShortfall {
        needed: Default::default(),
        max_binding_bytes: 128 << 20,
        line_binding_exceeded,
    }))
}

#[test]
fn a_frame_that_outgrew_its_buffers_is_drawn_again_until_it_fits() {
    let mut queue = NativeFrameQueue::default();
    for _ in 0..MOST_OUTGROWN_FRAMES {
        assert!(queue.may_draw_again(0, &shortfall(false)));
    }
    assert!(!queue.may_draw_again(0, &shortfall(false)));
    assert!(
        queue.may_draw_again(1, &shortfall(false)),
        "each window counts its own frames"
    );
    queue.drew(0);
    assert!(queue.may_draw_again(0, &shortfall(false)));
}

#[test]
fn a_frame_too_big_for_the_card_and_other_failures_are_not_drawn_again() {
    let mut queue = NativeFrameQueue::default();
    let readback = Arc::new(netrender::VelloError::CurveQualityReadbackFailed);
    for failure in [
        shortfall(true),
        RasterizeFailure::SourceError("unsupported border".into()),
        RasterizeFailure::ProviderError(readback),
    ] {
        assert!(!queue.may_draw_again(0, &failure));
    }
}

#[test]
fn waiting_lens_gets_its_turn_before_primary_restarts() {
    let primary = WindowId::from_raw(1);
    let lens = WindowId::from_raw(2);
    let mut queue = NativeFrameQueue::default();
    assert!(queue.prepare(primary));
    assert!(!queue.prepare(lens));
    queue.cancel(primary);
    assert!(
        !queue.prepare(primary),
        "primary stole the waiting lens turn"
    );
    assert!(queue.prepare(lens));
    queue.cancel(lens);
    assert!(queue.prepare(primary));
}

#[test]
fn retired_window_stops_driving_the_native_completion_clock() {
    let window = WindowId::from_raw(1);
    let mut queue = NativeFrameQueue::default();
    assert!(queue.prepare(window));
    assert!(queue.active());
    queue.cancel(window);
    assert!(!queue.active());
    assert!(!queue.wants(window, false));
}

#[test]
fn only_the_pending_window_can_advance_a_queued_redraw() {
    let primary = WindowId::from_raw(1);
    let lens = WindowId::from_raw(2);
    for (owner, other) in [(primary, lens), (lens, primary)] {
        let mut waiting = VecDeque::new();
        assert!(redraw_due(other, Some(owner), &waiting, true));
        waiting.push_back(other);
        assert!(redraw_due(owner, Some(owner), &waiting, false));
        assert!(!redraw_due(other, Some(owner), &waiting, false));
        assert!(!redraw_due(other, Some(owner), &waiting, true));
        assert!(redraw_due(other, None, &waiting, false));
        waiting.push_back(owner);
        assert!(!redraw_due(owner, None, &waiting, true));
    }
}

#[test]
fn model_invalidation_survives_a_submission_snapshot() {
    let queue = NativeFrameQueue::default();
    let submitted_revision = queue.revision();
    queue.invalidate();
    assert_ne!(submitted_revision, queue.revision());
    let next_submission = queue.revision();
    assert_eq!(
        next_submission,
        queue.revision(),
        "completion alone changed model revision"
    );
}

#[test]
fn native_and_checked_child_windows_share_one_fair_turn_queue() {
    let primary = WindowId::from_raw(1);
    let child = WindowId::from_raw(2);
    let lens = WindowId::from_raw(3);
    let mut queue = NativeFrameQueue::default();
    assert!(queue.prepare(primary));
    assert!(!queue.prepare(child));
    assert!(!queue.prepare(lens));
    queue.cancel(primary);
    assert!(!queue.prepare(primary));
    assert!(queue.prepare(child));
    queue.cancel(child);
    assert!(!queue.prepare(primary));
    assert!(queue.prepare(lens));
    queue.cancel(lens);
    assert!(queue.prepare(primary));
}
