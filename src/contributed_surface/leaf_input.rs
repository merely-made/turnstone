use cambium::{Modifiers, PointerButton, SurfaceLeafEvent, custom_leaf_key, leaf_modifiers};
use layout_dom_api::LayoutDom;
use sprigging::{CancelReason, LeafInput, LeafModifiers, Size};

use super::*;

impl ContributedSurfacePane {
    #[cfg(test)]
    pub(crate) fn cover(&mut self, css: &str) {
        self.stylesheet.push_str(css);
    }

    pub(super) fn is_leaf(&self, node: NodeId) -> bool {
        self.session.shown_leaves().is_some_and(|leaves| {
            custom_leaf_key(&*self.dom.borrow(), node).is_some_and(|key| leaves.contains(&key))
        })
    }

    pub(super) fn focused_leaf(&self) -> Option<NodeId> {
        self.session.focus().filter(|node| self.is_leaf(*node))
    }

    /// The point in the leaf's own box, and that box's size.
    fn leaf_place(&self, node: NodeId, x: f32, y: f32) -> Option<cambium::LeafPlace> {
        let (left, top, width, height) = self.painted_rect(node)?;
        let scale = self.viewport.2;
        Some((
            ((x - left) / scale, (y - top) / scale),
            (width / scale, height / scale),
        ))
    }

    fn leaf_size(&self, node: Option<NodeId>) -> Size {
        let (_, (width, height)) = node
            .and_then(|node| self.leaf_place(node, 0.0, 0.0))
            .unwrap_or_default();
        Size { width, height }
    }

    fn tell_leaf(&mut self, event: SurfaceLeafEvent) -> Option<SurfaceRequest> {
        let effects = self.session.dispatch_leaf(event)?;
        Some(self.apply(effects))
    }

    pub(super) fn leaf_press(&mut self, x: f32, y: f32) -> Option<SurfaceRequest> {
        let node = self.hit_test(x, y).filter(|node| self.is_leaf(*node))?;
        let place = self.leaf_place(node, x, y)?;
        self.tell_leaf(SurfaceLeafEvent::Press {
            node,
            button: PointerButton::Primary,
            modifiers: LeafModifiers::default(),
            place,
        })
    }

    pub(super) fn leaf_move(&mut self, x: f32, y: f32) -> Option<SurfaceRequest> {
        let place = self.leaf_place(self.session.held_leaf()?, x, y);
        self.tell_leaf(SurfaceLeafEvent::Move {
            modifiers: LeafModifiers::default(),
            place,
        })
    }

    pub(super) fn leaf_release(&mut self, x: f32, y: f32) -> Option<SurfaceRequest> {
        let place = self.leaf_place(self.session.held_leaf()?, x, y);
        self.tell_leaf(SurfaceLeafEvent::Release {
            button: PointerButton::Primary,
            modifiers: LeafModifiers::default(),
            place,
        })
    }

    /// `None` when no leaf held the pointer.
    pub(crate) fn cancel_leaf(&mut self, reason: CancelReason) -> Option<SurfaceRequest> {
        self.session.held_leaf()?;
        self.tell_leaf(SurfaceLeafEvent::Cancel(reason))
    }

    pub(super) fn leaf_wheel(
        &mut self,
        node: NodeId,
        (dx, dy): (f32, f32),
        (x, y): (f32, f32),
    ) -> Option<SurfaceRequest> {
        if !self.is_leaf(node) {
            return None;
        }
        let (local, (width, height)) = self.leaf_place(node, x, y)?;
        let scale = self.viewport.2;
        self.tell_leaf(SurfaceLeafEvent::Once {
            node,
            input: LeafInput::Wheel {
                local,
                delta: (dx / scale, dy / scale),
                modifiers: leaf_modifiers(Modifiers::default()),
            },
            size: Size { width, height },
        })
    }

    pub(super) fn leaf_key(&mut self, event: &KeyEvent) -> Option<SurfaceRequest> {
        self.session.shown_leaves()?;
        let size = self.leaf_size(self.focused_leaf());
        self.tell_leaf(SurfaceLeafEvent::Key {
            event: event.clone(),
            size,
        })
    }

    /// An assistive request the leaf itself offers, such as Increment.
    pub(super) fn leaf_access(
        &mut self,
        node: NodeId,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) -> Option<SurfaceRequest> {
        let id = accesskit::NodeId(self.dom.borrow().opaque_id(node));
        let (tree, _) = self.accessibility_tree()?;
        let offered = tree.nodes.iter().any(|(at, said)| {
            *at == id && !said.is_hidden() && !said.is_disabled() && said.supports_action(action)
        });
        if !offered || !self.is_leaf(node) {
            return None;
        }
        let size = self.leaf_size(Some(node));
        self.tell_leaf(SurfaceLeafEvent::Once {
            node,
            input: LeafInput::Semantic { action, data },
            size,
        })
    }

    /// Adds what each leaf says of itself, under what its element already says.
    pub(super) fn describe_leaves(
        &self,
        dom: &ScriptedDom,
        tree: &mut accesskit::TreeUpdate,
        nodes: &HashMap<accesskit::NodeId, NodeId>,
    ) {
        let Some(leaves) = self.session.shown_leaves() else {
            return;
        };
        for (id, said) in &mut tree.nodes {
            if let Some(key) = nodes.get(id).and_then(|node| custom_leaf_key(dom, *node)) {
                leaves.describe_element(&key, said);
                sprigging::restrict_actions(said);
            }
        }
    }
}
