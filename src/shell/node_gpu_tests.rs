use cartography::canvas::Canvas;

use super::*;

#[test]
fn the_node_tier_is_on_unless_switched_off() {
    assert!(nodes_enabled_from(None));
    assert!(nodes_enabled_from(Some("on")));
    assert!(nodes_enabled_from(Some("")));
    assert!(!nodes_enabled_from(Some("off")));
    assert!(!nodes_enabled_from(Some(" OFF ")));
}

pub(crate) fn handles() -> Option<netrender::WgpuHandles> {
    let handles = netrender::boot().ok()?;
    println!("adapter: {}", handles.adapter.get_info().name);
    Some(handles)
}

pub(crate) fn tree_canvas(n: usize) -> Canvas {
    let mut canvas = Canvas::with_graph(crate::scenario::seed::tree_graph(n));
    canvas.resize(1280, 800);
    canvas.reseed();
    canvas
}

#[test]
fn a_pane_draws_on_the_graphics_card_while_the_setting_is_on() {
    let Some(handles) = handles() else {
        eprintln!("no wgpu adapter: skipping the map drawing setting");
        return;
    };
    let mut app = crate::app::App::test_stub();
    let pane = app.default_graph_pane();
    app.graph_runtimes.set_node_device(Some(gpu_node_device_for(&handles)));
    for on in [true, false, true] {
        let mut chrome = app.shell_chrome_config().clone();
        chrome.appearance.gpu_map = on;
        app.set_shell_chrome_config(chrome);
        app.graph_pane_frame(pane, 800, 600).unwrap();
        assert_eq!(app.graph_pane_node_target(pane).is_some(), on);
    }
}

#[test]
fn the_node_tier_texture_composes_into_the_scene_raster() {
    use netrender::{ColorLoad, NetrenderOptions, SceneOp, SourceAlpha, external_image_key};
    let Some(handles) = handles() else {
        eprintln!("no wgpu adapter: skipping the node tier composition receipt");
        return;
    };
    let renderer = netrender::create_netrender_instance(
        handles,
        NetrenderOptions { tile_cache_size: Some(256), enable_vello: true, ..Default::default() },
    )
    .expect("vello renderer");
    let (w, h) = (1280u32, 800u32);
    let mut canvas = tree_canvas(400);
    canvas.set_gpu_node_device(Some(cartography::canvas::gpu_node_device_for(
        &renderer.wgpu_device.core,
    )));
    canvas.set_gpu_node_tier(true);
    canvas.set_gpu_node_target(crate::app::node_texture_key(crate::panes::PaneId(u64::from(u32::MAX))), 1.0);
    for _ in 0..120 {
        canvas.frame(w, h);
    }
    let (scene, _) = canvas.frame(w, h);
    let target = canvas.gpu_node_target().expect("the tier is on");
    let key = external_image_key(target.key);
    assert!(
        scene.ops.iter().any(|op| matches!(op, SceneOp::Image(image) if image.key == key)),
        "the scene places the node texture"
    );
    renderer.stage_external_image(key, &target.view, target.size, SourceAlpha::Premultiplied, target.generation);
    let out = renderer.wgpu_device.core.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("node tier composition"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let clear = wgpu::Color { r: 0.08, g: 0.09, b: 0.11, a: 1.0 };
    renderer.render_vello_scaled(&scene, &out.create_view(&Default::default()), ColorLoad::Clear(clear), 1.0);
    let pixels = renderer.wgpu_device.read_rgba8_texture(&out, w, h);
    let at = |x: f32, y: f32| {
        let i = ((y as u32).min(h - 1) * w + (x as u32).min(w - 1)) as usize * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    if let Some(path) = std::env::var_os("TURNSTONE_NODE_TIER_PNG") {
        image::save_buffer(path, &pixels, w, h, image::ColorType::Rgba8).expect("write png");
    }
    let mut seen = std::collections::HashMap::new();
    for pixel in pixels.chunks_exact(4) {
        *seen.entry([pixel[0], pixel[1], pixel[2]]).or_insert(0u32) += 1;
    }
    let (ground, _) = seen.into_iter().max_by_key(|(_, count)| *count).unwrap();
    let mut checked = 0;
    for (key, _) in canvas.graph().nodes() {
        let Some(body) = canvas.node_billboard(key) else { continue };
        let (x, y) = (body.center.x, body.center.y);
        if x < 8.0 || y < 8.0 || x > w as f32 - 8.0 || y > h as f32 - 8.0 {
            continue;
        }
        if canvas.node_body_rect(key).is_none() {
            continue;
        }
        assert_ne!(at(x, y), ground, "node at ({x}, {y}) is on the ground");
        checked += 1;
    }
    assert!(checked > 20, "{checked} nodes checked");
    println!("composed {checked} nodes; {:?}", canvas.gpu_node_stats());
}
