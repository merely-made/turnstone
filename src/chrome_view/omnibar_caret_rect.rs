// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl ChromeSurfaces {
    /// The omnibar caret's box in the primary window, in layout pixels, read
    /// from the last chrome layout: in the bar's inline field while the line
    /// edits there, else in the card.
    pub(crate) fn omnibar_caret_rect(&self) -> Option<(f32, f32, f32, f32)> {
        let state = self.runner.state();
        if !state.open {
            return None;
        }
        let root = self.runner.window_root(*self.projections.first()?)?;
        let dom = self.dom.borrow();
        let namespace = layout_dom_api::Namespace::default();
        let (key, value) = if state.inline_address {
            (INLINE_ADDRESS_ATTR, "true")
        } else {
            ("data-key", crate::a11y::OMNIBAR_KEY)
        };
        let key = key.into();
        let field = subtree(&dom, root)
            .into_iter()
            .find(|node| dom.attribute(*node, &namespace, &key) == Some(value))?;
        let caret = subtree(&dom, field)
            .into_iter()
            .find(|node| dom.has_class(*node, cambium::FIELD_CARET_CLASS))
            .unwrap_or(field);
        self.layouts.first()?.node_rect(&dom, root, caret)
    }
}

fn subtree(dom: &ScriptedDom, root: genet_scripted_dom::NodeId) -> Vec<genet_scripted_dom::NodeId> {
    let mut out = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        out.push(node);
        pending.extend(dom.dom_children(node));
    }
    out
}
