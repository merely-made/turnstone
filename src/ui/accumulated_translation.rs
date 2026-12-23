use super::*;

pub(super) fn accumulated_translation<D>(
    dom: &D,
    snapshot: &LiverySnapshot,
    node: DomNodeId,
) -> (f32, f32)
where
    D: LayoutDom<NodeId = DomNodeId>,
{
    fn from_root<D>(dom: &D, snapshot: &LiverySnapshot, node: DomNodeId) -> Option<(f32, f32)>
    where
        D: LayoutDom<NodeId = DomNodeId>,
    {
        #[cfg(test)]
        super::projection_work_tests::geometry_visit();
        let own = node_transform_translation(snapshot, node);
        if node == dom.document() {
            return Some(own);
        }
        let inherited = from_root(dom, snapshot, dom.parent(node)?)?;
        Some((inherited.0 + own.0, inherited.1 + own.1))
    }
    from_root(dom, snapshot, node).unwrap_or_default()
}
