//! Shared by the opt-in native readback and the web receipt, not the app.
use cambium::{GraphCanvasNode, GraphCanvasSubgraph, GraphCanvasSwatch};
use cartography::canvas::BoardFit;
use graphshell_host::board::{BoardEvent, RemoteBoard};
use scenery::{Button, FrameStamp, Input, Modifiers, PointerKind};

pub(super) const LABEL: &str = "Scale target";

pub(super) fn model(slot: u64) -> GraphCanvasSwatch<u8, ()> {
    let mut s = GraphCanvasSwatch::new(
        slot,
        GraphCanvasSubgraph {
            nodes: vec![GraphCanvasNode {
                id: 1,
                kind: (),
                position: (0.45, 0.6),
                label: LABEL.into(),
                key: None,
            }],
            edges: vec![],
        },
    )
    .with_size(360, 200);
    s.show_labels = false;
    s.show_expand = false;
    s
}

pub(super) fn color(_: &()) -> cambium::ColorF {
    cambium::ColorF {
        r: 0.08,
        g: 0.32,
        b: 0.83,
        a: 1.,
    }
}

/// Scan the two centre lines at physical pixel centres. The accessible
/// rectangle supplies only the start point, never an edge.
pub(super) fn cross_section(
    name: &str,
    bounds: [f32; 4],
    scale: f32,
    limit: u32,
    mut hits: impl FnMut(f32, f32) -> bool,
) -> [i32; 4] {
    let [l, t, r, b] = bounds;
    let (cx, cy) = (
        ((l + r) * 0.5).floor() as i32,
        ((t + b) * 0.5).floor() as i32,
    );
    let mut contains = |x: i32, y: i32| hits((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
    assert!(
        contains(cx, cy),
        "{name}: missed centre of {bounds:?} at {scale}"
    );
    let mut walk = |dx, dy| {
        (1..limit as i32)
            .find(|d| !contains(cx + dx * d, cy + dy * d))
            .expect("hit extends outside frame")
    };
    let pick = [
        cx - walk(-1, 0) + 1,
        cy - walk(0, -1) + 1,
        cx + walk(1, 0),
        cy + walk(0, 1),
    ];
    pick
}

pub(super) fn board_hits(
    board: &mut RemoteBoard,
    stamp: FrameStamp,
    size: (u32, u32),
    fit: BoardFit,
) -> impl FnMut(f32, f32) -> bool + '_ {
    let mut expected = None;
    move |x, y| {
        let at = sceno::Vec2::new(x, y);
        let held = Modifiers::NONE;
        let down = Input::Down {
            pointer: 1,
            kind: PointerKind::Mouse,
            button: Button::Right,
            at,
            held,
            time: 0,
        };
        board.input(stamp, size, fit, &down).unwrap();
        let events = board
            .input(
                stamp,
                size,
                fit,
                &Input::Up {
                    pointer: 1,
                    at,
                    held,
                    time: 1,
                },
            )
            .unwrap();
        events.into_iter().any(|event| match event {
            BoardEvent::Context(Some(id), _) => expected.get_or_insert_with(|| id.clone()) == &id,
            _ => false,
        })
    }
}
