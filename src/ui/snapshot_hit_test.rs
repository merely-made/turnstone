use super::*;

pub(super) fn snapshot_hit_test<D>(
    dom: &D,
    snapshot: &LiverySnapshot,
    x: f32,
    y: f32,
    element_scroll: &HashMap<DomNodeId, (f32, f32)>,
    viewport_scroll: (f32, f32),
    viewport: (u32, u32),
) -> Option<DomNodeId>
where
    D: LayoutDom<NodeId = DomNodeId>,
{
    let within = |at: f32, extent: u32| (0.0..=extent as f32).contains(&at);
    if !within(x, viewport.0) || !within(y, viewport.1) {
        return None;
    }
    genet_livery::hit_test_with_scroll(
        dom,
        snapshot.styles(),
        snapshot.fragments(),
        element_scroll,
        x + viewport_scroll.0,
        y + viewport_scroll.1,
    )
}
