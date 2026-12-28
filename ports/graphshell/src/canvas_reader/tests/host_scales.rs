//! Device-density readback of the three production surfaces. Run with
//! SHARED_VIEW_DIR set to local evidence storage, never to the checkout.
use super::*;
#[path = "../../shared_scale_fixture.rs"]
mod fixture;
use cambium_rootstock::{
    Host, HostOptions, HostState, HostWake, HostWindow, ProducerRole, Runner, ScriptedDom,
    WindowDom, project_semantics,
};
use cartography::canvas::{BoardFit, CameraView, Face};
use fixture::*;
use genet_render_host::RenderCore;
use scenery::Input;
use serde_json::json;
use std::{path::Path, sync::Arc};

type Rect = [f32; 4];
type Native = Host<Page, Logic, View>;

struct Window(f64);
impl HostWindow for Window {
    fn request_redraw(&self) {}
    fn inner_size(&self) -> (u32, u32) {
        (
            (WIDTH as f64 * self.0) as u32,
            (HEIGHT as f64 * self.0) as u32,
        )
    }
    fn scale_factor(&self) -> f64 {
        self.0
    }
    fn set_text_input(&self, _: Option<cambium_rootstock::TextPurpose>) {}
    fn set_ime_cursor_area(&self, _: f64, _: f64, _: f64, _: f64) {}
}

struct BoardReader(ProducerSemantics);
impl TextureProducer for BoardReader {
    fn render(&mut self, _: &ProducerContext<'_>) -> Option<ProducedTexture> {
        None
    }
    fn semantics(&self) -> Option<ProducerSemantics> {
        Some(self.0.clone())
    }
}

fn host(scale: f32, canvas: Rc<RefCell<Canvas>>, logic: Logic) -> Native {
    let mut state = HostState::new();
    state.window = Some(Box::new(Window(f64::from(scale))));
    state.runner = Some(Runner::new(
        Rc::new(RefCell::new(ScriptedDom::new())),
        logic,
        Page { canvas },
    ));
    state.shared.sheet = format!("body {{margin:0;}} {}", cambium::GRAPH_CANVAS_SWATCH_CSS);
    let wake = HostWake::new(state.wake_pending.clone(), Arc::new(|| {}));
    Host::new(
        HostOptions::default(),
        None,
        cambium_rootstock::HostHooks::inert(),
        state,
        wake,
    )
}

fn semantic(host: &mut Native, label: &str) -> (Rect, Option<cambium_rootstock::NodeId>) {
    let (width, height) = host.logical_size();
    host.set_surface_size(width, height);
    host.relayout(width, height);
    let dom = host.s.runner.as_ref().unwrap().dom();
    let dom = dom.borrow();
    let dom = WindowDom::document(&dom);
    let mut projection = project_semantics(
        &dom,
        host.s.layout.as_ref().unwrap(),
        &host.s.shared.leaves,
        &host.s.shared.producers,
        None,
    );
    let &(id, _) = projection
        .tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .unwrap_or_else(|| {
            panic!(
                "missing {label:?} in {:?}",
                projection
                    .tree
                    .nodes
                    .iter()
                    .filter_map(|(_, n)| n.label())
                    .collect::<Vec<_>>()
            )
        });
    // AccessKit stores local bounds. Resolve the relative placements
    // before the native bridge installs its device transform on the root.
    let logical = projection.absolute_bounds(id).unwrap();
    let root = projection.tree.tree.as_ref().unwrap().root;
    let root_transform = |tree: &TreeUpdate| {
        tree.nodes
            .iter()
            .find(|(key, _)| *key == root)
            .unwrap()
            .1
            .transform()
            .copied()
            .unwrap_or(accesskit::Affine::IDENTITY)
    };
    assert_eq!(
        root_transform(&projection.tree),
        accesskit::Affine::IDENTITY
    );
    cambium_winit_a11y::scale_tree_to_window(&mut projection.tree, &dom, host.layout_scale());
    let b = root_transform(&projection.tree).transform_rect_bbox(logical);
    (
        [b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32],
        projection.dom_targets.get(&id).copied(),
    )
}

fn capture(
    dir: &Path,
    core: &RenderCore,
    name: &str,
    scene: &netrender::Scene,
    scale: f32,
    bounds: Rect,
    mut hits: impl FnMut(f32, f32) -> bool,
) {
    let (w, h) = Window(f64::from(scale)).inner_size();
    // Count actual completed submissions on this surface. Deliberately
    // repaint the same retained frame: bounds alone cannot detect staleness.
    let mut frames = (1..=2).map(|frame| {
        let (tex, _) = core.rasterize_scaled(
            scene,
            w,
            h,
            netrender::ColorLoad::Clear(wgpu::Color::WHITE),
            scale,
        );
        let image = core.read_rgba8_texture(&tex, w, h).unwrap();
        let pick = cross_section(name, bounds, scale, w.max(h), &mut hits);
        (frame, image, pick)
    });
    let (previous, _, previous_pick) = frames.next().unwrap();
    let (frame, image, pick) = frames.next().unwrap();
    let stem = format!("{name}-{}", (scale * 100.) as u32);
    let path = dir.join(&stem);
    image::save_buffer(
        path.with_extension("png"),
        &image.rgba,
        w,
        h,
        image::ColorType::Rgba8,
    )
    .unwrap();
    std::fs::write(
        path.with_extension("json"),
        json!({
            "frame":frame, "earlier": {"frame":previous, "pick":previous_pick},
            "surface":name,"scale":scale,"width":w,"height":h,"semantic":bounds,"pick":pick
        })
        .to_string(),
    )
    .unwrap();
    for (p, s) in pick.into_iter().zip(bounds) {
        assert!(
            (p as f32 - s).abs() <= 1.1,
            "{name}: {pick:?} vs {bounds:?} at {scale}"
        );
    }
}

fn map(dir: &Path, core: &RenderCore, scale: f32) {
    use crate::{local_edit, product::ProductHost};
    use graphshell_host::mere_host::FIXTURE_WEB_ADDRESS;
    use kernel::geometry::PortablePoint;
    const ADDRESS: &str = "mere://scene/host-scale";
    let mut app = app();
    app.mount_local().unwrap();
    let graph = app.host.graph();
    let (key, node) = graph.get_node_by_url(FIXTURE_WEB_ADDRESS).unwrap();
    let member = node.id;
    let positions: Vec<_> = graph
        .nodes()
        .enumerate()
        .map(|(index, (id, _))| {
            let far = 2000. + index as f32 * 200.;
            (
                id,
                if id == key {
                    // Saving adds the scene's own graph node at the origin.
                    PortablePoint::new(800., 900.)
                } else {
                    PortablePoint::new(far, far)
                },
            )
        })
        .collect();
    let mut c = Canvas::with_graph(graph.clone());
    c.resize(WIDTH, HEIGHT);
    c.set_physics_paused(true);
    c.set_layout_strategy(Some("grid.default".into()));
    c.apply_strategy_positions(&positions);
    c.apply_strategy_to_view();
    c.set_node_face(member, Face::Bare);
    c.set_node_size(member, 56.);
    c.set_camera(CameraView {
        offset: (-196., -488.),
        zoom: 1.,
    });
    let saved = c.viewport();
    let scene = c
        .capture_scene("Host scale", "grid.default", "page")
        .unwrap();
    app.host.save_product_scene(ADDRESS, &scene).unwrap();
    let edit = pollster::block_on(local_edit::save_metadata(
        &mut app,
        member,
        "Scale edit",
        "alpha,beta",
        2,
    ))
    .unwrap();
    local_edit::sync_canvas_metadata(&mut c, &edit).unwrap();
    assert_eq!(c.viewport(), saved);
    c.set_camera(CameraView {
        offset: (80., 25.),
        zoom: 2.,
    });
    let reopened = app.host.product_scene(ADDRESS).unwrap();
    c.restore_scene(app.host.graph(), &reopened, (WIDTH, HEIGHT))
        .unwrap();
    assert_eq!(c.viewport(), saved);
    assert!(c.physics_paused());
    c.frame(WIDTH, HEIGHT);
    let stale = c.map_frame().unwrap();
    let scene = c.frame(WIDTH, HEIGHT).0;
    let stamp = c.map_frame().unwrap();
    assert_ne!(stale, stamp);
    let row = c.describe_items(1).items.remove(0);
    assert_eq!(row.member, member);
    assert!(row.name.contains(&edit.title), "{}", row.name);
    let item = c.map_items(member).next().unwrap();
    assert_eq!(
        c.map_item_at(stamp, (604., 412.)),
        Some(item),
        "{:?}",
        c.describe_items(8)
    );
    let canvas = Rc::new(RefCell::new(c));
    let mut host = host(scale, canvas.clone(), view);
    host.s
        .shared
        .producers
        .register(
            SLOT,
            Reader {
                canvas: canvas.clone(),
                plant: Plant::None,
            },
            &[],
        )
        .unwrap();
    let (bounds, _) = semantic(&mut host, &row.name);
    let mut c = canvas.borrow_mut();
    assert!(c.map_item_at(stale, (604., 412.)).is_none());
    capture(dir, core, "map", &scene, scale, bounds, |x, y| {
        c.map_item_at(stamp, (x, y)) == Some(item)
    });
    assert!(canvas_act(&mut c, row.key, DRAG_INTENT, Plant::None));
    assert!(c.key_move_by(15., 20.));
    assert!(c.end_key_move(false));
    assert_eq!(c.viewport(), saved);
}

fn board(dir: &Path, core: &RenderCore, scale: f32) {
    use cartography::canvas::{ArrangementAction, PermittedActions};
    use graphshell_host::board::BoardEvent;
    use scenery::{Button, Key, PointerKind};
    let mut app = app();
    let session = app.mount_fixture_remote().unwrap();
    let mounted = app.client.mounted(&session).unwrap();
    let revision = mounted.scene.revision;
    assert!(!mounted.presentation.offers.is_empty());
    let mut board = RemoteBoard::new();
    board.sync(
        Some(mounted),
        Some(mounted.scene.revision.0),
        None,
        Speed::REAL_TIME,
    );
    let fit = BoardFit::new(24., 24., 24., 24.);
    let scene = board.scene().paint(board.board(), WIDTH, HEIGHT, fit);
    let children = board_children(&board, WIDTH, HEIGHT, fit);
    let name = children.first().unwrap().name.clone();
    let key = children[0].key;
    assert!(
        mounted
            .presentation
            .offers
            .values()
            .flatten()
            .any(|offer| offer.semantics.label == name)
    );
    let mut host = host(scale, sample_canvas(), view);
    host.s
        .shared
        .producers
        .register(
            SLOT,
            BoardReader(ProducerSemantics {
                name: Some("Remote board".into()),
                role: Some(ProducerRole::List),
                children,
            }),
            &[],
        )
        .unwrap();
    let (bounds, _) = semantic(&mut host, &name);
    let size = (WIDTH, HEIGHT);
    let stamp = board.present(WIDTH, HEIGHT, fit);
    capture(
        dir,
        core,
        "board",
        &scene,
        scale,
        bounds,
        board_hits(&board, stamp, size, fit, key),
    );
    let (_, label, [x, y, w, h]) = board.semantic_cards(WIDTH, HEIGHT, fit)[0].clone();
    assert_eq!(name, label);
    let at = sceno::Vec2::new(x + w * 0.5, y + h * 0.5);
    let held = Default::default();
    let down = Input::Down {
        pointer: 1,
        kind: PointerKind::Touch,
        button: Button::Left,
        at,
        held,
        time: 1,
    };
    let drag = Input::Move {
        pointer: 1,
        at: sceno::Vec2::new(at.x + 20., at.y + 8.),
        held,
    };
    let send = |board: &mut RemoteBoard, input| {
        let frame = board.present(WIDTH, HEIGHT, fit);
        board.input(frame, size, fit, &input).unwrap()
    };
    send(&mut board, down);
    send(
        &mut board,
        Input::Up {
            pointer: 1,
            at,
            held,
            time: 10,
        },
    );
    let id = board.focused_card().unwrap().to_owned();
    assert_eq!(id, key.to_string());
    assert!(board.selected_cards().contains(&id));
    let before = board.board().position(&id).unwrap();
    send(&mut board, down);
    let events = send(&mut board, drag);
    assert!(
        events.contains(&BoardEvent::MoveStarted(id.clone())),
        "{events:?}"
    );
    let moved = board.board().position(&id).unwrap();
    assert_ne!(moved, before);
    let cancel = Input::Cancel { pointer: 1 };
    send(&mut board, cancel);
    assert_eq!(board.board().position(&id), Some(before));
    // Withdrawal ends a permitted drag as a release, not as capture loss.
    send(&mut board, down);
    send(&mut board, drag);
    board
        .board_mut()
        .set_permitted_actions(PermittedActions::without(ArrangementAction::Drag));
    assert_eq!(board.board().position(&id), Some(moved));
    assert!(!board.board_mut().drag_move(moved.0 + 50., moved.1));
    send(&mut board, cancel);
    send(&mut board, down);
    assert!(
        !send(&mut board, drag)
            .iter()
            .any(|e| matches!(e, BoardEvent::MoveStarted(_) | BoardEvent::Moved(..)))
    );
    send(&mut board, cancel);
    assert_eq!(board.board().position(&id), Some(moved));
    send(
        &mut board,
        Input::Key {
            key: Key::Next,
            held,
        },
    );
    assert_ne!(board.focused_card().unwrap(), id);
    assert_eq!(
        app.client.mounted(&session).unwrap().scene.revision,
        revision
    );
    let stamp = board.present(WIDTH, HEIGHT, fit);
    board.present(WIDTH + 20, HEIGHT, fit);
    assert!(
        board
            .input(stamp, size, fit, &Input::Cancel { pointer: 1 })
            .is_err()
    );
}

fn swatch_view(_: &Page) -> View {
    Box::new(cambium::graph_canvas_swatch(
        &model(SLOT),
        |_: &mut Page, _| {},
        |_: &mut Page, _| {},
        |_: &mut Page| {},
    ))
}

fn swatch(dir: &Path, core: &RenderCore, scale: f32) {
    let mut host = host(scale, sample_canvas(), swatch_view);
    host.s
        .shared
        .leaves
        .insert(SLOT, Box::new(model(SLOT).paint_leaf(color)));
    let (bounds, node) = semantic(&mut host, LABEL);
    let node = node.unwrap();
    let capture_data = host.capture_portable().unwrap();
    let painted = cambium_rootstock::CheckedCapture::new(capture_data)
        .unwrap()
        .translate()
        .unwrap();
    capture(
        dir,
        core,
        "swatch",
        &painted.scene,
        scale,
        bounds,
        |x, y| host.hit_at(x, y) == Some(node),
    );
}

#[test]
#[ignore = "native device readback, writes local pixels to SHARED_VIEW_DIR"]
fn native_surfaces_at_device_scales() {
    let dir = std::env::var_os("SHARED_VIEW_DIR").expect("set SHARED_VIEW_DIR");
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let core = RenderCore::boot(netrender::NetrenderOptions {
        enable_vello: true,
        tile_cache_size: Some(128),
        ..Default::default()
    })
    .unwrap();
    for scale in [0.75, 1., 1.5, 2.] {
        map(dir, &core, scale);
        board(dir, &core, scale);
        swatch(dir, &core, scale);
    }
}
