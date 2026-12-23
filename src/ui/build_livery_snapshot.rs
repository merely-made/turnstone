use super::*;

pub(super) fn build_livery_snapshot<D>(
    dom: &D,
    sheet: &str,
    w: u32,
    h: u32,
    mut text: TextSystem,
) -> LiverySnapshot<D::NodeId>
where
    D: LayoutDom,
    D::NodeId: Copy + Eq + Hash,
{
    let started = std::time::Instant::now();
    let device = Device::screen(w as f32, h as f32);
    let styles = resolve_styles(
        dom,
        &StyleSet::cambium(&[sheet]),
        &device,
        &InteractionStates::default(),
    );
    crate::reactive_render::completed(
        cambium::reactive_diagnostics::DiagnosticKind::RendererStyleCompleted,
    );
    let styled = std::time::Instant::now();
    let images = HashMap::new();
    let result = layout_with_text_system(
        dom,
        &styles,
        w as f32,
        h as f32,
        device.viewport_sizes,
        &mut text,
        &images,
    );
    if result.is_err() {
        crate::reactive_render::completed(
            cambium::reactive_diagnostics::DiagnosticKind::RendererWorkFailed,
        );
    }
    let (styles, fragments) = result.expect("Turnstone Livery/Buckram layout");
    crate::reactive_render::completed(
        cambium::reactive_diagnostics::DiagnosticKind::RendererLayoutCompleted,
    );
    let laid = std::time::Instant::now();
    let content_extent = content_extent(dom, &fragments);
    tracing::debug!(
        target: "turnstone::layout",
        style_ms = (styled - started).as_secs_f64() * 1000.0,
        layout_ms = (laid - styled).as_secs_f64() * 1000.0,
        nodes = {
            let mut nodes = 0_usize;
            walk_dom(dom, dom.document(), &mut |_| nodes += 1);
            nodes
        },
        "interface laid out"
    );
    LiverySnapshot {
        styles,
        fragments,
        text,
        content_extent,
    }
}
