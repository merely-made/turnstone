use super::*;

#[test]
fn saved_revision_labels_only_add_ids_when_the_labels_collide() {
    let choices = vec![
        RevisionChoice {
            id: Uuid::from_u128(1),
            cursor: 3,
            shapes: "Turtle first.ttl".into(),
        },
        RevisionChoice {
            id: Uuid::from_u128(2),
            cursor: 3,
            shapes: "Turtle second.ttl".into(),
        },
    ];
    assert_eq!(
        revision_label(&choices[0], &choices),
        "View saved revision 3 · Turtle first.ttl"
    );
    let mut duplicates = choices;
    duplicates[1].shapes = duplicates[0].shapes.clone();
    assert_ne!(
        revision_label(&duplicates[0], &duplicates),
        revision_label(&duplicates[1], &duplicates)
    );
}

// Use the native pane and production sheet. Only the OS window is substituted.
pub(crate) fn capture(source: KeptSource, report: Report, path: &std::path::Path) {
    use cambium_rootstock::{Host, HostOptions, HostState, HostWake, HostWindow};
    use std::sync::Arc;
    const W: u32 = 760;
    const H: u32 = 1440;
    struct Window;
    impl HostWindow for Window {
        fn request_redraw(&self) {}
        fn inner_size(&self) -> (u32, u32) {
            (W, H)
        }
        fn scale_factor(&self) -> f64 {
            1.0
        }
        fn set_text_input(&self, _: Option<cambium_rootstock::TextPurpose>) {}
        fn set_ime_cursor_area(&self, _: f64, _: f64, _: f64, _: f64) {}
    }
    let mut pane = SwatchPane::new(RESOURCE_NEIGHBORHOOD);
    pane.runner.update(move |s| {
        s.viewport_w = W as f32;
        s.viewport_h = H as f32;
        s.swatch_h = 160.;
        s.sections.push((
            "source",
            "Kept source",
            vec![crate::sections::SectionRow {
                id: None,
                text: report.origin.clone(),
                activate: None,
            }],
        ));
        let selection = s.neighborhood.as_mut().unwrap();
        selection.validation.kept = Some(source);
        selection.validation.result = Some(Ok(report));
    });
    let mut state = HostState::new();
    state.window = Some(Box::new(Window));
    state.runner = Some(pane.runner);
    state.shared.sheet = crate::ui::cambium_sheet(&Default::default());
    let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    let mut host: Host<SwatchState, fn(&SwatchState) -> SwatchView, SwatchView> = Host::new(
        HostOptions::default(),
        None,
        cambium_rootstock::HostHooks::inert(),
        state,
        wake,
    );
    let (width, height) = host.logical_size();
    host.set_surface_size(width, height);
    host.relayout(width, height);
    let capture = host.capture_portable().unwrap();
    let painted = cambium_rootstock::CheckedCapture::new(capture)
        .unwrap()
        .translate()
        .unwrap();
    let core = genet_render_host::RenderCore::boot(netrender::NetrenderOptions {
        enable_vello: true,
        tile_cache_size: Some(128),
        ..Default::default()
    })
    .unwrap();
    let (tex, _) = core.rasterize_scaled(
        &painted.scene,
        W,
        H,
        netrender::ColorLoad::Clear(wgpu::Color::WHITE),
        1.,
    );
    let pixels = core.read_rgba8_texture(&tex, W, H).unwrap();
    assert!(pixels.rgba.chunks_exact(4).any(|p| p != &pixels.rgba[..4]));
    image::save_buffer(path, &pixels.rgba, W, H, image::ColorType::Rgba8).unwrap();
}
