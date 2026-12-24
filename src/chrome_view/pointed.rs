use super::*;

impl ChromeSurfaces {
    pub(crate) fn focused(&self, slot: usize) -> Option<genet_scripted_dom::NodeId> {
        self.runner.focus(*self.projections.get(slot)?)
    }

    pub(crate) fn show_focus(&mut self, shown: bool) {
        self.focus_shown = shown;
    }

    pub(super) fn shown_focus(&self, slot: usize) -> Option<genet_scripted_dom::NodeId> {
        let node = self.focused(slot).filter(|_| self.focus_shown)?;
        let pressed_only = slot == 0 && self.area.is_none() && self.area_of(node).is_some();
        (!pressed_only).then_some(node)
    }

    pub(crate) fn point_at(
        &mut self,
        slot: usize,
        at: Option<(f32, f32)>,
        w: u32,
        h: u32,
    ) -> Pointed {
        let resting =
            |layout: &crate::ui::RetainedSubtreeLayout| at.is_none() && layout.pointer_is_away();
        if self.layouts.get(slot).is_none_or(resting) {
            return Pointed::default();
        }
        self.absorb_dom_mutations();
        let Some(root) = self
            .projections
            .get(slot)
            .and_then(|id| self.runner.window_root(*id))
        else {
            return Pointed::default();
        };
        let sheet = crate::ui::chrome_sheet(&self.appearance);
        let scale = self.window_scale(slot);
        let dom = self.dom.borrow();
        let layout = &mut self.layouts[slot];
        layout.set_scale(scale);
        let (over, changed) = layout.point_at(&dom, root, &sheet, (w, h), at);
        let covers = over.is_some_and(|node| node != root && dom.parent(node) != Some(root));
        Pointed { covers, changed }
    }
}
