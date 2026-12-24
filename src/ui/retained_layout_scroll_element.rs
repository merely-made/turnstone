use super::*;

pub(super) fn nearest(start: f32, length: f32, extent: f32) -> f32 {
    if start < 0.0 {
        start
    } else {
        (start + length - extent).clamp(0.0, start)
    }
}

impl RetainedLayout {
    pub(crate) fn reset_element_scroll(&mut self, dom: &ScriptedDom, node: DomNodeId) {
        if let Some((layout, owner)) = self.inline_target() {
            if cambium_rootstock::WindowDom::new(dom, owner).contains(node) {
                layout.borrow_mut().reset_element_scroll(dom, node);
            }
        } else {
            self.element_scroll.remove(&node);
            self.projections.get_mut().clear();
        }
    }

    pub(crate) fn scroll_element_to(
        &mut self,
        dom: &ScriptedDom,
        owner: DomNodeId,
        target: DomNodeId,
    ) -> bool {
        let (Some(owner_rect), Some(target_rect)) =
            (self.painted_rect(dom, owner), self.painted_rect(dom, target))
        else {
            return false;
        };
        self.scroll_element(dom, owner, owner_rect.1 - target_rect.1);
        true
    }

    pub(crate) fn reveal_in(
        &mut self,
        dom: &ScriptedDom,
        owner: DomNodeId,
        target: DomNodeId,
    ) -> bool {
        let (Some(frame), Some(rect)) =
            (self.painted_rect(dom, owner), self.painted_rect(dom, target))
        else {
            return false;
        };
        let by = nearest(rect.1 - frame.1, rect.3, frame.3);
        cambium_rootstock::WindowDom::new(dom, owner).contains(target)
            && by != 0.0
            && self.scroll_element(dom, owner, -by)
    }

    pub(crate) fn scroll_element(&mut self, dom: &ScriptedDom, node: DomNodeId, dy: f32) -> bool {
        if let Some((layout, owner)) = self.inline_target() {
            return cambium_rootstock::WindowDom::new(dom, owner).contains(node)
                && layout.borrow_mut().scroll_element(dom, node, dy);
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return false;
        };
        let Some(fragment) = snapshot.fragments().get(node) else {
            return false;
        };
        let subtree = cambium_rootstock::WindowDom::new(dom, node);
        let extent = content_extent(&subtree, snapshot.fragments());
        let max = (extent.1 - fragment.y - fragment.height).max(0.0);
        if max <= 0.0 {
            return false;
        }
        let offset = self.element_scroll.entry(node).or_default();
        offset.1 = (offset.1 - dy / self.scale).clamp(0.0, max);
        self.projections.get_mut().clear();
        true
    }
}
