use super::*;

#[cfg(test)]
thread_local! {
    static PAINT_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn count_paint_calls<R>(work: impl FnOnce() -> R) -> (R, usize) {
    PAINT_CALLS.with(|count| count.set(0));
    let result = work();
    (result, PAINT_CALLS.with(std::cell::Cell::get))
}

pub(super) fn paint_snapshot(
    dom: &cambium_rootstock::WindowDom<'_>,
    snapshot: &mut LiverySnapshot,
    w: u32,
    h: u32,
    element_scroll: &HashMap<DomNodeId, (f32, f32)>,
    viewport_scroll: (f32, f32),
) -> LiveryPaintList {
    #[cfg(test)]
    PAINT_CALLS.with(|count| count.set(count.get() + 1));
    let started = std::time::Instant::now();
    let planes = snapshot.paint_planes();
    let painted = emit_paint_list_with_text_system_scrolled_with_images(
        dom,
        planes.styles,
        planes.fragments,
        DeviceIntSize::new(w as i32, h as i32),
        0,
        planes.text,
        element_scroll,
        &HashMap::new(),
    )
    .translated(-viewport_scroll.0, -viewport_scroll.1);
    crate::reactive_render::completed(
        cambium::reactive_diagnostics::DiagnosticKind::RendererPaintCompleted,
    );
    tracing::debug!(
        target: "turnstone::layout",
        paint_ms = started.elapsed().as_secs_f64() * 1000.0,
        commands = painted.commands().len(),
        "interface painted"
    );
    painted
}
