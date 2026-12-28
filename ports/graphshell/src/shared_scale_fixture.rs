//! Shared by the opt-in native readback and the web receipt, not the app.
use cambium::{GraphCanvasNode, GraphCanvasSubgraph, GraphCanvasSwatch};
use cartography::canvas::BoardFit;
use graphshell_host::board::RemoteBoard;
use scenery::FrameStamp;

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

/// These targets are single items, not folds. Scan the displayed frame by
/// the reader's item key; injecting context clicks would cancel live touches.
pub(super) fn board_hits(
    board: &RemoteBoard,
    stamp: FrameStamp,
    size: (u32, u32),
    fit: BoardFit,
    key: u64,
) -> impl FnMut(f32, f32) -> bool + '_ {
    let frame = board.scene().displayed(board.board(), size.0, size.1, fit).unwrap();
    assert_eq!(stamp, frame.stamp());
    let expected = frame.instance(&u32::try_from(key).unwrap().to_string()).unwrap();
    move |x, y| frame.view().item_at(sceno::Vec2::new(x, y)) == Some(expected)
}
