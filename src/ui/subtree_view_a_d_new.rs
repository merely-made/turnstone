use super::*;

impl<'a, D: LayoutDom> SubtreeView<'a, D> {
    pub(super) fn new(dom: &'a D, root: D::NodeId) -> Self {
        Self { dom, root }
    }
}
