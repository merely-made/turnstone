//! Test-only cross sections on the frame the web host just presented.
//! Read the accessibility mirror and the compositor pixels independently in Chrome.
use super::*;
use cambium_rootstock::HostTree;
#[path = "../shared_scale_fixture.rs"]
mod fixture;
use fixture::*;

type Context<'a> = AppCtx<'a, TreePage, Logic, Child>;
const SLOT: u64 = 0x5ca1e;
const ATTR: &str = "data-shared-scale";

pub(super) fn prepare(root: &Element, canvas: &mut Canvas, width: u32, height: u32) {
    if root.get_attribute(ATTR).as_deref() != Some("map") {
        return;
    }
    use cartography::canvas::{CameraView, Face};
    let member = uuid::Uuid::from_u128(1 << 64);
    canvas.set_physics_paused(true);
    canvas.set_node_face(member, Face::Bare);
    canvas.set_node_size(member, 56.);
    canvas.set_camera(CameraView {
        offset: (width as f32 * 0.4, height as f32 * 0.5),
        zoom: 1.,
    });
}

pub(super) fn view(page: &TreePage) -> Option<Child> {
    (page.root.get_attribute(ATTR).as_deref() == Some("swatch")).then(|| {
        Box::new(cambium::graph_canvas_swatch(
            &model(SLOT),
            |page: &mut TreePage, _| {
                let _ = page.root.set_attribute("data-hit", LABEL);
            },
            |_: &mut TreePage, _| {},
            |_: &mut TreePage| {},
        )) as Child
    })
}

pub(super) fn register(ctx: &mut Context<'_>) {
    if ctx.runner.state().root.get_attribute(ATTR).as_deref() == Some("swatch") {
        ctx.leaves
            .insert(SLOT, Box::new(model(SLOT).paint_leaf(color)));
    }
}

fn targets(ctx: &Context<'_>, surface: &str, scale: f32) -> Option<(String, [i32; 4])> {
    let scan =
        |[x, y, w, h]: [f32; 4], (dx, dy): (f32, f32), hits: &mut dyn FnMut(f32, f32) -> bool| {
            let bounds = [x + dx, y + dy, x + w + dx, y + h + dy].map(|n| n * scale);
            cross_section(surface, bounds, scale, 4096, |x, y| hits(x - dx, y - dy))
        };
    if surface == "swatch" {
        let dom = ctx.runner.dom();
        let dom = dom.borrow();
        let ns = Namespace::from("");
        let attr = LocalName::from("aria-label");
        let mut pending = vec![ctx.runner.mount()];
        let node = std::iter::from_fn(|| {
            let node = pending.pop()?;
            pending.extend(dom.dom_children(node));
            Some(node)
        })
        .find(|node| dom.attribute(*node, &ns, &attr) == Some(LABEL))?;
        drop(dom);
        let (x, y, w, h) = ctx.painted_rect(node)?;
        let pick = scan([x, y, w, h], (0., 0.), &mut |x, y| {
            ctx.painted_hit(x, y) == Some(node)
        });
        return Some((LABEL.into(), pick));
    }
    let shared = &ctx.runner.state().shared;
    let (x, y, _, _) = ctx.producer_content_rect(CANVAS_KEY)?;
    if surface == "board" {
        let remote = shared.remote.borrow();
        let (stamp, (w, h), fit) = remote.displayed_board()?;
        let (key, name, rect) = remote.board.semantic_cards(w, h, fit).into_iter().nth(5)?;
        let mut test = board_hits(&remote.board, stamp, (w, h), fit, key);
        let pick = scan(rect, (x, y), &mut test);
        return Some((name, pick));
    }
    let canvas = shared.canvas.borrow();
    let stamp = canvas.map_frame()?;
    let row = canvas.describe_items(1).items.into_iter().next()?;
    let item = canvas.map_items(row.member).next()?;
    let pick = scan(row.rect, (x, y), &mut |x, y| {
        canvas.map_item_at(stamp, (x, y)) == Some(item)
    });
    Some((row.name, pick))
}

pub(super) fn observe(ctx: &Context<'_>) {
    let root = &ctx.runner.state().root;
    if !root.has_attribute("data-measure") {
        return;
    }
    let Some(surface) = root.get_attribute(ATTR) else {
        return;
    };
    let Some(frame) = ctx.presentation else {
        return;
    };
    if let Some((name, pick)) = targets(ctx, &surface, frame.layout_scale) {
        let mut data = json!({"surface": surface,"frame":frame.sequence,"scale":frame.layout_scale,"name":name,"pick":pick});
        if surface == "board" {
            let remote = ctx.runner.state().shared.remote.borrow();
            data["board"] = json!({
                "selected": remote.board.selected_cards(),
                "focus": remote.board.focused_card(),
                "revision": remote.mounted().map(|m| m.scene.revision.0),
            });
        }
        let _ = root.set_attribute("data-sample", &data.to_string());
        let _ = root.remove_attribute("data-measure");
    }
}

#[wasm_bindgen]
pub fn shared_view_measure() {
    TREE.with_borrow(|tree| {
        if let Some(tree) = tree {
            tree.appearance.window().request_redraw();
        }
    });
}
