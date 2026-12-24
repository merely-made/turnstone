use super::*;

pub(crate) fn section_in(dom: &ScriptedDom, from: DomNodeId, section: &str) -> Option<DomNodeId> {
    let namespace = layout_dom_api::Namespace::default();
    let key = "data-section".into();
    let mut pending = vec![from];
    while let Some(node) = pending.pop() {
        if dom.attribute(node, &namespace, &key) == Some(section) {
            return Some(node);
        }
        pending.extend(dom.dom_children(node));
    }
    None
}

impl RetainedLayout {
    pub(crate) fn bring_to_top(
        &self,
        dom: &ScriptedDom,
        node: DomNodeId,
        scroll: &mut PaneScroll,
    ) -> bool {
        let Some((_, top, _, _)) = self.painted_rect(dom, node) else {
            return false;
        };
        scroll.nudge(0.0, top);
        true
    }
}
