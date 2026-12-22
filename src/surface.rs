use crate::panes::PaneId;
use uuid::Uuid;

#[path = "surface/appearance.rs"]
pub(crate) mod appearance;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn full(w: u32, h: u32) -> Self {
        Self::new(0.0, 0.0, w as f32, h as f32)
    }

    pub fn dest(&self) -> [f32; 4] {
        [self.x, self.y, self.x + self.w, self.y + self.h]
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn to_local(&self, px: f32, py: f32) -> (f32, f32) {
        (px - self.x, py - self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    Graph(PaneId),
    Content(Uuid),
    Pane(PaneId),
    Divider(u32),
    Chrome,
    Frame,
    FloatFrame(PaneId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub id: SurfaceId,
    pub kind: SurfaceKind,
    pub rect: Rect,
}

impl SurfaceKind {
    pub fn label(&self) -> &'static str {
        match self {
            SurfaceKind::Graph(_) => "graph",
            SurfaceKind::Content(_) => "content",
            SurfaceKind::Pane(_) => "pane",
            SurfaceKind::Divider(_) => "divider",
            SurfaceKind::Chrome => "chrome",
            SurfaceKind::Frame => "frame",
            SurfaceKind::FloatFrame(_) => "float-frame",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceId(pub u64);

impl SurfaceId {
    pub const GRAPH_BASE: u64 = 0x0047_5241_0000_0000;
    pub const CHROME: SurfaceId = SurfaceId(0x0054_4348_0000_0000);

    pub fn graph(pane: PaneId) -> Self {
        SurfaceId(Self::GRAPH_BASE | pane.0)
    }

    pub fn content(node: Uuid) -> Self {
        let (hi, lo) = node.as_u64_pair();
        SurfaceId(hi ^ lo)
    }

    pub fn content_appearance(node: Uuid, appearance: u64) -> Self {
        let (hi, lo) = node.as_u64_pair();
        SurfaceId((hi ^ lo).rotate_left(17) ^ appearance.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }

    pub fn pane(id: PaneId) -> Self {
        SurfaceId(id.0.wrapping_add(2))
    }

    pub fn divider(index: u32) -> Self {
        SurfaceId(0x0044_4956_0000_0000 | index as u64)
    }

    pub(crate) fn frame_window(slot: usize) -> Self {
        SurfaceId(0x0054_4652_0000_0000 | slot as u64)
    }

    pub fn for_kind(kind: SurfaceKind) -> Self {
        match kind {
            SurfaceKind::Graph(pane) => Self::graph(pane),
            SurfaceKind::Chrome => Self::CHROME,
            SurfaceKind::Frame => SurfaceId(0x0054_4652_0000_0000),
            SurfaceKind::FloatFrame(id) => SurfaceId(0x0054_464c_0000_0000 | id.0),
            SurfaceKind::Content(node) => Self::content(node),
            SurfaceKind::Pane(id) => Self::pane(id),
            SurfaceKind::Divider(i) => Self::divider(i),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusTarget {
    Graph(PaneId),
    Chrome,
    Content { node: Uuid, appearance: SurfaceId },
    Pane(PaneId),
}

impl Default for FocusTarget {
    fn default() -> Self {
        Self::Graph(PaneId(0))
    }
}

impl FocusTarget {
    pub fn label(&self) -> &'static str {
        match self {
            FocusTarget::Graph(_) => "graph",
            FocusTarget::Chrome => "chrome",
            FocusTarget::Content { .. } => "content",
            FocusTarget::Pane(_) => "pane",
        }
    }
}

pub fn assemble(
    base: &[(SurfaceKind, Rect)],
    tiles: &[(Uuid, Rect)],
    content: Option<(Uuid, Rect)>,
    chrome: Option<Rect>,
) -> Vec<Surface> {
    let mut surfaces: Vec<Surface> = base
        .iter()
        .map(|&(kind, rect)| Surface {
            id: SurfaceId::for_kind(kind),
            kind,
            rect,
        })
        .collect();
    for &(node, rect) in tiles {
        surfaces.push(Surface {
            id: SurfaceId::content(node),
            kind: SurfaceKind::Content(node),
            rect,
        });
    }
    if let Some((node, rect)) = content {
        surfaces.push(Surface {
            id: SurfaceId::content(node),
            kind: SurfaceKind::Content(node),
            rect,
        });
    }
    if let Some(rect) = chrome {
        surfaces.push(Surface {
            id: SurfaceId::CHROME,
            kind: SurfaceKind::Chrome,
            rect,
        });
    }
    surfaces
}

pub fn content_rect(full: Rect) -> Rect {
    let split = (full.w * 0.4).round();
    Rect::new(split, full.y, full.w - split, full.h)
}

pub fn hit_test(surfaces: &[Surface], focus: FocusTarget, px: f32, py: f32) -> Option<HitResult> {
    for surface in surfaces.iter().rev() {
        if surface.kind == SurfaceKind::Frame {
            continue;
        }
        if matches!(surface.kind, SurfaceKind::Chrome) && focus != FocusTarget::Chrome {
            continue;
        }
        if surface.rect.contains(px, py) {
            let (lx, ly) = surface.rect.to_local(px, py);
            return Some(HitResult {
                id: surface.id,
                kind: surface.kind,
                local: (lx, ly),
            });
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitResult {
    pub id: SurfaceId,
    pub kind: SurfaceKind,
    pub local: (f32, f32),
}

#[cfg(test)]
pub fn focus_for_press(surfaces: &[Surface], focus: FocusTarget, px: f32, py: f32) -> FocusTarget {
    match hit_test(surfaces, focus, px, py) {
        Some(hit) => match hit.kind {
            SurfaceKind::Graph(pane) => FocusTarget::Graph(pane),
            SurfaceKind::Chrome => FocusTarget::Chrome,
            SurfaceKind::Content(node) => FocusTarget::Content {
                node,
                appearance: hit.id,
            },
            SurfaceKind::Pane(_)
            | SurfaceKind::Divider(_)
            | SurfaceKind::Frame
            | SurfaceKind::FloatFrame(_) => focus,
        },
        None => focus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn plan(w: u32, h: u32, content_node: Option<Uuid>, chrome_present: bool) -> Vec<Surface> {
        let full = Rect::full(w, h);
        assemble(
            &[(SurfaceKind::Graph(PaneId(0)), full)],
            &[],
            content_node.map(|n| (n, content_rect(full))),
            chrome_present.then_some(full),
        )
    }

    #[test]
    fn workbench_tiles_compose_as_content_surfaces() {
        let full = Rect::full(1000, 800);
        let tile_a = Rect::new(500.0, 30.0, 240.0, 770.0);
        let tile_b = Rect::new(750.0, 30.0, 250.0, 770.0);
        let plan = assemble(
            &[(
                SurfaceKind::Graph(PaneId(4)),
                Rect::new(0.0, 0.0, 500.0, 800.0),
            )],
            &[(node(2), tile_a), (node(3), tile_b)],
            None,
            Some(full),
        );
        let kinds: Vec<_> = plan.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SurfaceKind::Graph(PaneId(4)),
                SurfaceKind::Content(node(2)),
                SurfaceKind::Content(node(3)),
                SurfaceKind::Chrome,
            ]
        );
        let hit = hit_test(&plan, FocusTarget::Graph(PaneId(4)), 760.0, 100.0).expect("hit");
        assert_eq!(hit.kind, SurfaceKind::Content(node(3)));
        assert_eq!(hit.local, (10.0, 70.0));
    }

    #[test]
    fn canvas_only_when_nothing_else_present() {
        let plan = plan(800, 600, None, false);
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].kind, SurfaceKind::Graph(PaneId(0)));
        assert_eq!(plan[0].rect, Rect::full(800, 600));
    }

    #[test]
    fn content_is_inset_so_the_canvas_stays_visible() {
        let full = Rect::full(1000, 800);
        let content = content_rect(full);
        assert!(content.w < full.w, "content must not span the full width");
        assert!(content.x > 0.0, "canvas must remain visible to the left");
        assert_eq!(content.h, full.h);
    }

    #[test]
    fn z_order_is_canvas_then_content_then_chrome() {
        let plan = plan(800, 600, Some(node(7)), true);
        let kinds: Vec<_> = plan.iter().map(|s| s.kind).collect();
        assert_eq!(
            kinds,
            vec![
                SurfaceKind::Graph(PaneId(0)),
                SurfaceKind::Content(node(7)),
                SurfaceKind::Chrome
            ]
        );
    }

    #[test]
    fn a_content_surface_keeps_its_id_across_frames() {
        let a = SurfaceId::content(node(42));
        let b = SurfaceId::content(node(42));
        assert_eq!(a, b, "same node must map to the same surface id");
        assert_ne!(a, SurfaceId::content(node(43)));
    }

    #[test]
    fn content_and_chrome_ids_do_not_alias_the_reserved_ones() {
        let c = SurfaceId::content(node(9));
        assert_ne!(c, SurfaceId::graph(PaneId(0)));
        assert_ne!(c, SurfaceId::CHROME);
        assert_ne!(SurfaceId::graph(PaneId(0)), SurfaceId::CHROME);
    }

    #[test]
    fn pointer_over_content_hits_content_in_local_space() {
        let full = Rect::full(1000, 800);
        let plan = plan(1000, 800, Some(node(1)), false);
        let hit = hit_test(&plan, FocusTarget::Graph(PaneId(0)), 500.0, 300.0).expect("hit");
        assert_eq!(hit.kind, SurfaceKind::Content(node(1)));
        assert_eq!(hit.local, (100.0, 300.0));
        let hit = hit_test(&plan, FocusTarget::Graph(PaneId(0)), 100.0, 300.0).expect("hit");
        assert_eq!(hit.kind, SurfaceKind::Graph(PaneId(0)));
        let _ = full;
    }

    #[test]
    fn chrome_swallows_input_only_when_focused() {
        let plan = plan(800, 600, None, true);
        let hit = hit_test(&plan, FocusTarget::Graph(PaneId(0)), 400.0, 300.0).expect("hit");
        assert_eq!(hit.kind, SurfaceKind::Graph(PaneId(0)));
        let hit = hit_test(&plan, FocusTarget::Chrome, 400.0, 300.0).expect("hit");
        assert_eq!(hit.kind, SurfaceKind::Chrome);
    }

    #[test]
    fn pressing_a_surface_focuses_it() {
        let plan = plan(1000, 800, Some(node(5)), false);
        assert_eq!(
            focus_for_press(&plan, FocusTarget::Graph(PaneId(0)), 700.0, 400.0),
            FocusTarget::Content {
                node: node(5),
                appearance: SurfaceId::content(node(5)),
            }
        );
        assert_eq!(
            focus_for_press(
                &plan,
                FocusTarget::Content {
                    node: node(5),
                    appearance: SurfaceId::content(node(5)),
                },
                100.0,
                400.0,
            ),
            FocusTarget::Graph(PaneId(0))
        );
    }

    #[test]
    fn dest_emits_corners_not_offset_plus_size() {
        let r = Rect::new(410.0, 0.0, 614.0, 600.0);
        assert_eq!(r.dest(), [410.0, 0.0, 1024.0, 600.0]);
        assert_eq!(Rect::full(800, 600).dest(), [0.0, 0.0, 800.0, 600.0]);
    }

    #[test]
    fn abutting_rects_never_both_claim_a_point() {
        let left = Rect::new(0.0, 0.0, 400.0, 800.0);
        let right = Rect::new(400.0, 0.0, 600.0, 800.0);
        assert!(left.contains(399.0, 0.0) && !right.contains(399.0, 0.0));
        assert!(right.contains(400.0, 0.0) && !left.contains(400.0, 0.0));
    }
}
