use std::collections::HashMap;
use std::time::{Duration, Instant};

use kernel::geometry::PortablePoint;
use kernel::graph::apply::{add_node, assert_relation};
use kernel::graph::{Graph, NodeKey, RelationClaim};
use mere::profile::core::ids as core_ids;

use super::App;
use crate::action::Action;
use crate::chrome_view::ChromeSurfaces;

const SIZES: &str = "TURNSTONE_SCALE_SIZES";
const LINKS: &str = "TURNSTONE_SCALE_LINKS";
const CEILING: &str = "TURNSTONE_SCALE_CEILING_MS";
const ONLY: &str = "TURNSTONE_SCALE_ONLY";
const HOLD: &str = "TURNSTONE_SCALE_HOLD_MS";
const RASTER: &str = "TURNSTONE_SCALE_RASTER";
#[cfg(feature = "canvas-gpu-nodes")]
const GPU: &str = "TURNSTONE_SCALE_GPU";
const SPACING: f32 = 64.0;
const VIEW: (u32, u32) = (1280, 800);
const DRAWS_TO_FIT: usize = 8;

fn setting(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn list(name: &str) -> Option<Vec<String>> {
    std::env::var(name)
        .ok()
        .map(|value| value.split(',').map(|item| item.trim().to_owned()).collect())
}

fn grid_width(nodes: usize) -> usize {
    (nodes as f64).sqrt().ceil().max(1.0) as usize
}

pub(crate) fn linked_graph(nodes: usize, links: usize) -> Graph {
    let width = grid_width(nodes);
    let mut graph = Graph::new();
    let mut keys: Vec<NodeKey> = Vec::with_capacity(nodes);
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for index in 0..nodes {
        let key = add_node(
            &mut graph,
            Some(uuid::Uuid::from_u128(0x5ca1_e000 + index as u128)),
            format!("https://data{}.example/item/{index}", index % 97),
            PortablePoint::zero(),
        );
        for _ in 0..links.min(index) {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let roll = (state >> 33) as usize;
            let back = match roll % 10 {
                0 => 1 + roll / 10 % index,
                1..=5 => 1 + roll / 10 % 6,
                _ => (width + roll / 10 % 7).saturating_sub(3),
            };
            let target = keys[index - back.clamp(1, index)];
            assert_relation(
                &mut graph,
                target,
                key,
                RelationClaim::of(core_ids::REL_HYPERLINK),
            );
        }
        keys.push(key);
    }
    graph
}

pub(crate) fn grid_positions(graph: &Graph) -> Vec<(NodeKey, PortablePoint)> {
    let width = grid_width(graph.node_count());
    graph
        .nodes()
        .map(|(key, node)| {
            let index = (node.id.as_u128() - 0x5ca1_e000) as usize;
            let nudge = |salt: usize| ((index * salt) % 17) as f32 - 8.0;
            let at = PortablePoint::new(
                (index % width) as f32 * SPACING + nudge(7),
                (index / width) as f32 * SPACING + nudge(11),
            );
            (key, at)
        })
        .collect()
}

struct Raster {
    renderer: netrender::Renderer,
    target: wgpu::Texture,
}

impl Raster {
    fn new() -> Option<Self> {
        let handles = netrender::boot().ok()?;
        println!("scale\tadapter\t{}", handles.adapter.get_info().name);
        let renderer = netrender::create_netrender_instance(
            handles,
            netrender::NetrenderOptions {
                tile_cache_size: Some(256),
                enable_vello: true,
                ..Default::default()
            },
        )
        .ok()?;
        let target = renderer
            .wgpu_device
            .core
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("scale table"),
                size: wgpu::Extent3d {
                    width: VIEW.0,
                    height: VIEW.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
        Some(Self { renderer, target })
    }

    fn draw(
        &self,
        app: &App,
        pane: crate::panes::PaneId,
        scene: &netrender::Scene,
    ) -> Result<Vec<u8>, String> {
        #[cfg(feature = "canvas-gpu-nodes")]
        if let Some(texture) = app.graph_pane_node_target(pane) {
            self.renderer.stage_external_image(
                netrender::external_image_key(texture.key),
                &texture.view,
                texture.size,
                netrender::SourceAlpha::Premultiplied,
                texture.generation,
            );
        }
        let _ = (app, pane);
        self.renderer
            .render_vello_scaled_checked(
                scene,
                &self.target.create_view(&Default::default()),
                netrender::ColorLoad::Clear(wgpu::Color::BLACK),
                1.0,
            )
            .map_err(|error| format!("{error:?}"))?;
        let pixels = self
            .renderer
            .wgpu_device
            .read_rgba8_texture(&self.target, VIEW.0, VIEW.1);
        match self.renderer.poll_vello_curve_quality() {
            Ok(_) => Ok(pixels),
            Err(error) => Err(format!("{error:?}")),
        }
    }

    fn draw_until_it_fits(
        &self,
        app: &App,
        pane: crate::panes::PaneId,
        scene: &netrender::Scene,
    ) -> Result<Vec<u8>, String> {
        let mut drawn = self.draw(app, pane, scene);
        for refused in 1..=DRAWS_TO_FIT {
            if drawn.is_ok() {
                break;
            }
            println!("scale\trefused drawing\t{refused}");
            drawn = self.draw(app, pane, scene);
        }
        drawn
    }
}

fn measure_map(bench: &mut Bench, app: &mut App, raster: Option<&Raster>) {
    let pane = app.default_graph_pane();
    if !bench.runs("first frame") {
        return;
    }
    let frame = |app: &mut App| app.graph_pane_frame(pane, VIEW.0, VIEW.1).expect("a map").0;
    app.with_graph_pane(pane, |canvas| {
        let places = grid_positions(canvas.graph());
        canvas.resize(VIEW.0, VIEW.1);
        canvas.set_physics_paused(true);
        canvas.land_paused_positions(&places);
        canvas.set_physics_paused(false);
        canvas.park_physics();
    });
    bench.once("first frame", || frame(app));
    for (at_rest, panning, drawn) in [
        ("frame", "panning frame", "drawing"),
        ("close frame", "close panning frame", "close drawing"),
    ] {
        app.with_graph_pane(pane, |canvas| {
            canvas.fit_visible();
            if at_rest != "frame" {
                let centre = canvas.world_point_at((VIEW.0 as f32 / 2.0, VIEW.1 as f32 / 2.0));
                canvas.set_camera(cartography::canvas::CameraView {
                    offset: (
                        VIEW.0 as f32 / 2.0 - centre.0,
                        VIEW.1 as f32 / 2.0 - centre.1,
                    ),
                    zoom: 1.0,
                });
            }
        });
        frame(app);
        bench.median(at_rest, 9, || {
            frame(app);
        });
        let mut step = 1.0;
        bench.median(panning, 9, || {
            step = -step;
            app.graph_pane_wheel(pane, 3.0 * step, 5.0 * step);
            frame(app);
        });
        if let Some(raster) = raster {
            let scene = frame(app);
            let mut last = raster.draw_until_it_fits(app, pane, &scene);
            bench.median(drawn, 5, || {
                last = raster.draw(app, pane, &scene);
            });
            let pixels = match last {
                Ok(pixels) => pixels,
                Err(error) => {
                    println!("scale\t{}\t{drawn}\tfailed: {error}\t0", bench.nodes);
                    continue;
                },
            };
            if let Ok(folder) = std::env::var("TURNSTONE_CAPTURE_DIR") {
                let name = format!("{}-{}.png", bench.nodes, drawn.replace(' ', "-"));
                image::save_buffer(
                    std::path::Path::new(&folder).join(name),
                    &pixels,
                    VIEW.0,
                    VIEW.1,
                    image::ColorType::Rgba8,
                )
                .expect("write the captured map");
            }
        }
    }
}

fn measure_overview(bench: &mut Bench, app: &App, raster: Option<&Raster>) {
    let mut overview = crate::swatch_pane::SwatchPane::new(crate::swatch_pane::GLOSS_MINIMAP);
    let (width, height) = (VIEW.0 as f32, VIEW.1 as f32);
    let scene = bench.once("first overview", || {
        overview.sync(app, width, height);
        overview.scene(VIEW.0, VIEW.1, 1.0)
    });
    bench.median("overview", 5, || {
        overview.sync(app, width, height);
        std::hint::black_box(overview.scene(VIEW.0, VIEW.1, 1.0));
    });
    let Some(raster) = raster else {
        return;
    };
    let pane = app.default_graph_pane();
    for round in 0..12 {
        let mut scene = scene.clone();
        scene.push_rect(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.004 * (1 + round % 2) as f32]);
        let started = Instant::now();
        let drawn = raster.draw(app, pane, &scene).is_ok();
        let took = started.elapsed().as_secs_f64() * 1000.0;
        let spans = raster.renderer.last_frame_timings().map_or(String::new(), |timings| {
            timings
                .spans
                .iter()
                .map(|span| format!("{}={:.2} ", span.name, span.duration.as_secs_f64() * 1000.0))
                .collect()
        });
        println!("scale\t{}\toverview drawing {round}\t{took:.2}\t{drawn}\t{} ops\t{spans}", bench.nodes, scene.ops.len());
    }
}

struct Bench {
    nodes: usize,
    ceiling: Duration,
    hold: Duration,
    only: Option<Vec<String>>,
    history: HashMap<&'static str, Vec<(usize, Duration)>>,
}

impl Bench {
    fn runs(&self, label: &'static str) -> bool {
        if self
            .only
            .as_ref()
            .is_some_and(|only| !only.iter().any(|name| name == label))
        {
            return false;
        }
        let Some((last, earlier)) = self
            .history
            .get(label)
            .and_then(|history| history.split_last())
        else {
            return true;
        };
        let steps = (self.nodes as f64 / last.0 as f64).ln();
        let power = earlier.last().map_or(1.0, |before| {
            (last.1.as_secs_f64() / before.1.as_secs_f64()).ln()
                / (last.0 as f64 / before.0 as f64).ln()
        });
        let expected = last.1.as_secs_f64() * (power.max(1.0) * steps).exp();
        if expected > self.ceiling.as_secs_f64() {
            println!(
                "scale\t{}\t{label}\tskipped, about {expected:.0} s\t0",
                self.nodes
            );
            return false;
        }
        true
    }

    fn once<R>(&mut self, label: &'static str, run: impl FnOnce() -> R) -> R {
        let started = Instant::now();
        let result = run();
        self.report(label, started.elapsed(), 1);
        result
    }

    fn median(&mut self, label: &'static str, rounds: usize, mut run: impl FnMut()) {
        if !self.runs(label) {
            return;
        }
        let mut times = Vec::with_capacity(rounds);
        let opened = Instant::now();
        while times.len() < rounds || opened.elapsed() < self.hold {
            let started = Instant::now();
            run();
            times.push(started.elapsed());
            if opened.elapsed() > self.ceiling.max(self.hold) {
                break;
            }
        }
        times.sort();
        self.report(label, times[times.len() / 2], times.len());
    }

    fn report(&mut self, label: &'static str, elapsed: Duration, rounds: usize) {
        self.history
            .entry(label)
            .or_default()
            .push((self.nodes, elapsed));
        println!(
            "scale\t{}\t{label}\t{:.3}\t{rounds}",
            self.nodes,
            elapsed.as_secs_f64() * 1000.0
        );
    }
}

// Replay the same five moves on an independent Roster. The ordinary
// measurement includes the test-only fresh rebuild; the control times the
// actual scroll + sync + draw directly and verifies the same frame afterwards.
fn roster_scroll_control(bench: &mut Bench, app: &App, pane: crate::panes::PaneId) {
    let mut roster = crate::cambium_pane::RosterGrid::new();
    for _ in 0..6 {
        roster.sync(app, pane, 480.0, 800.0);
    }
    for _ in 0..5 {
        std::hint::black_box(roster.scene(480, 800, 1.0));
    }
    let mut samples = [[Duration::ZERO; 5]; 5];
    for i in 0..5 {
        roster.defer_layout_check();
        let start = Instant::now();
        roster.scroll_by(0.0, 400.0);
        roster.sync(app, pane, 480.0, 800.0);
        samples[1][i] = start.elapsed();
        std::hint::black_box(roster.scene(480, 800, 1.0));
        samples[0][i] = start.elapsed();

        let start = Instant::now();
        let layout = roster.verify_frame();
        samples[4][i] = start.elapsed();
        samples[2][i] = Duration::from_micros(layout.style_us);
        samples[3][i] = Duration::from_micros(layout.layout_us);
        println!(
            "roster step={} nodes={} retained={} restyled={} fragments={}",
            i + 1,
            bench.nodes,
            layout.retained,
            layout.restyled_elements,
            layout.laid_out_fragments
        );
    }
    for (label, mut times) in [
        "roster scrolling production",
        "roster scroll and sync",
        "roster scroll style",
        "roster scroll layout",
        "roster fresh oracle",
    ]
    .into_iter()
    .zip(samples)
    {
        times.sort();
        bench.report(label, times[times.len() / 2], times.len());
    }
}

fn measure(bench: &mut Bench, links: usize, raster: Option<&Raster>) {
    let nodes = bench.nodes;
    let root = tempfile::tempdir().unwrap();
    let graph = bench.once("build graph", || linked_graph(nodes, links));
    bench.median("clone graph", 5, || {
        std::hint::black_box(graph.clone());
    });
    let mut app = App::test_stub_at(root.path().to_path_buf());
    app.viewport = (VIEW.0 as f32, VIEW.1 as f32);
    bench.once("adopt graph", || app.graph_runtimes.set_graph(graph));
    app.bind_behavior_journal().expect("fixture graph binding");
    #[cfg(feature = "canvas-gpu-nodes")]
    if let Some(raster) = raster.filter(|_| setting(GPU, 1) != 0) {
        app.graph_runtimes
            .set_node_device(Some(cartography::canvas::gpu_node_device_for(
                &raster.renderer.wgpu_device.core,
            )));
    }
    let pane = app.default_graph_pane();
    measure_map(bench, &mut app, raster);
    bench.median("pointer move", 9, || {
        app.graph_pane_cursor_moved(pane, 640.0, 400.0);
    });
    bench.median("hit test", 9, || {
        app.graph_pane_node_at_screen(pane, 640.0, 400.0);
    });
    let member = uuid::Uuid::from_u128(0x5ca1_e000 + nodes as u128 / 2);
    app.graph_pane_select_member(pane, member);
    let mut chrome = ChromeSurfaces::new();
    let slots = [(0, VIEW.0 as f32, VIEW.1 as f32)];
    bench.once("first chrome sync", || chrome.sync(&app, &slots));
    bench.median("chrome sync", 9, || chrome.sync(&app, &slots));
    let mut roster = crate::cambium_pane::RosterGrid::new();
    if bench.runs("first roster") {
        bench.once("first roster", || roster.sync(&app, pane, 480.0, 800.0));
        bench.median("roster", 5, || roster.sync(&app, pane, 480.0, 800.0));
        bench.median("roster drawing", 5, || {
            std::hint::black_box(roster.scene(480, 800, 1.0));
        });
        let replay = bench.runs("roster scrolling");
        bench.median("roster scrolling", 5, || {
            roster.scroll_by(0.0, 400.0);
            roster.sync(&app, pane, 480.0, 800.0);
            std::hint::black_box(roster.scene(480, 800, 1.0));
        });
        if replay {
            roster_scroll_control(bench, &app, pane);
        }
        let links = taproot::Selector::class("tab").containing("Links");
        let (x, y) = roster
            .resolve(&links, [0.0, 0.0, 480.0, 800.0])
            .expect("a Links tab");
        bench.once("first roster links", || {
            roster.click(x, y, 480, 800);
            roster.sync(&app, pane, 480.0, 800.0);
        });
        bench.median("roster links", 5, || roster.sync(&app, pane, 480.0, 800.0));
    }
    if bench.runs("first overview") {
        measure_overview(bench, &app, raster);
    }
    bench.median("observe", 3, || {
        std::hint::black_box(crate::observe::snapshot(&app));
    });
    bench.median("accessibility", 3, || {
        std::hint::black_box(crate::a11y::project_app(&app));
    });
    app.update(Action::OmnibarOpen { command: false });
    bench.once("first address key", || app.update(Action::OmnibarInsert("i".into())));
    bench.median("address key", 5, || {
        app.update(Action::OmnibarInsert("t".into()));
    });
    app.update(Action::OmnibarClose);
    app.update(Action::OmnibarOpen { command: true });
    bench.median("command key", 5, || {
        app.update(Action::OmnibarInsert("s".into()));
    });
    app.update(Action::OmnibarClose);
    if bench.runs("first save written") {
        let first = bench.once("first save prepared", || app.prepare_session_save().unwrap());
        bench.once("first save written", || first.write().unwrap());
        let (mut prepared, mut written) = (Vec::new(), Vec::new());
        for round in 0..5 {
            app.graph_runtimes
                .set_node_title_for(member, format!("Page renamed {round} times"));
            let started = Instant::now();
            let save = app.prepare_session_save().unwrap();
            prepared.push(started.elapsed());
            let started = Instant::now();
            save.write().unwrap();
            written.push(started.elapsed());
        }
        for (label, mut times) in [("save prepared", prepared), ("save written", written)] {
            times.sort();
            bench.report(label, times[times.len() / 2], times.len());
        }
        let path = app
            .session_dir()
            .join(pandect::session_graph_store::GRAPH_FILE);
        let bytes = std::fs::metadata(&path).unwrap().len();
        println!("scale\t{nodes}\tgraph file KiB\t{}\t1", bytes / 1024);
        bench.median("load", 1, || {
            std::hint::black_box(crate::session_graph_file::load(&path).unwrap());
        });
    }
    let open = |app: &mut App| {
        app.update(Action::OpenAddress(format!(
            "https://new.example/{}",
            uuid::Uuid::new_v4()
        )));
    };
    bench.median("open address", 5, || open(&mut app));
    bench.median("physics step", 3, || {
        app.graph_pane_frame(pane, VIEW.0, VIEW.1);
    });
    app.graph_runtimes
        .offload_physics(std::sync::Arc::new(|| {}));
    bench.median("frame after opening", 5, || {
        open(&mut app);
        app.graph_pane_frame(pane, VIEW.0, VIEW.1);
    });
}

#[test]
#[ignore = "a measurement: run with --ignored --nocapture in release"]
fn scale_table() {
    let links = setting(LINKS, 3);
    let raster = (setting(RASTER, 0) != 0).then(Raster::new).flatten();
    let mut bench = Bench {
        nodes: 0,
        ceiling: Duration::from_millis(setting(CEILING, 20_000) as u64),
        hold: Duration::from_millis(setting(HOLD, 0) as u64),
        only: list(ONLY),
        history: HashMap::new(),
    };
    for nodes in list(SIZES)
        .unwrap_or_else(|| vec!["1000".into(), "10000".into()])
        .iter()
        .filter_map(|size| size.parse().ok())
    {
        bench.nodes = nodes;
        measure(&mut bench, links, raster.as_ref());
    }
}

#[test]
fn a_linked_graph_has_its_nodes_and_links() {
    let graph = linked_graph(200, 3);
    assert_eq!(graph.nodes().count(), 200);
    assert!(graph.to_snapshot_at(0).resource_edges.len() > 500);
}
