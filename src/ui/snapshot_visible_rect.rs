use super::*;

pub(super) fn snapshot_visible_rect<D>(
    dom: &D,
    snapshot: &LiverySnapshot,
    node: DomNodeId,
    element_scroll: &HashMap<DomNodeId, (f32, f32)>,
    viewport_scroll: (f32, f32),
    viewport: (u32, u32),
) -> Option<NodeRect>
where
    D: LayoutDom<NodeId = DomNodeId>,
{
    if snapshot
        .styles()
        .computed_style(node, "visibility")
        .is_some_and(|value| matches!(value.as_str(), "hidden" | "collapse"))
    {
        return None;
    }
    let rect = snapshot_node_rect(dom, snapshot, node, element_scroll, viewport_scroll)?;
    let view = clipped_view(
        dom,
        snapshot,
        node,
        element_scroll,
        viewport_scroll,
        viewport,
    )?;
    intersect_rect(rect, view)
}

pub(super) fn clipped_view<D>(
    dom: &D,
    snapshot: &LiverySnapshot,
    node: DomNodeId,
    element_scroll: &HashMap<DomNodeId, (f32, f32)>,
    viewport_scroll: (f32, f32),
    viewport: (u32, u32),
) -> Option<NodeRect>
where
    D: LayoutDom<NodeId = DomNodeId>,
{
    let mut view = (0.0, 0.0, viewport.0 as f32, viewport.1 as f32);
    let mut ancestor = dom.parent(node);
    while let Some(parent) = ancestor {
        let clips = |property| {
            snapshot
                .styles()
                .computed_style(parent, property)
                .is_some_and(|value| value != "visible")
        };
        if clips("overflow-x") || clips("overflow-y") {
            let (x, y, width, height) =
                snapshot_node_rect(dom, snapshot, parent, element_scroll, viewport_scroll)?;
            let px = |property| {
                snapshot
                    .styles()
                    .computed_style(parent, property)
                    .and_then(|value| value.strip_suffix("px").and_then(|v| v.parse::<f32>().ok()))
                    .unwrap_or_default()
            };
            let (left, right) = (px("border-left-width"), px("border-right-width"));
            let (top, bottom) = (px("border-top-width"), px("border-bottom-width"));
            view = intersect_rect(
                view,
                (
                    x + left,
                    y + top,
                    (width - left - right).max(0.0),
                    (height - top - bottom).max(0.0),
                ),
            )?;
        }
        ancestor = dom.parent(parent);
    }
    Some(view)
}
