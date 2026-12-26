use super::*;

#[derive(Default)]
pub(super) struct Pointer {
    at: Option<(f32, f32)>,
    over: Option<DomNodeId>,
    focused: Option<DomNodeId>,
    focus_shows: bool,
    settled: Option<Settled>,
}

struct Settled {
    at: Option<(f32, f32)>,
    focused: Option<DomNodeId>,
    focus_shows: bool,
    viewport_scroll: (f32, f32),
    element_scroll: HashMap<DomNodeId, (f32, f32)>,
}

impl Pointer {
    pub(super) fn place(&mut self, at: Option<(f32, f32)>) {
        self.at = at;
    }

    pub(super) fn is_away(&self) -> bool {
        self.at.is_none() && self.over.is_none()
    }

    pub(super) fn focus(&mut self, node: Option<DomNodeId>, shows: bool) {
        self.focused = node;
        self.focus_shows = shows;
    }

    #[cfg(test)]
    pub(super) fn ringed(&self) -> Option<DomNodeId> {
        self.focused.filter(|_| self.focus_shows)
    }

    pub(super) fn over(&self) -> Option<DomNodeId> {
        self.over
    }

    pub(super) fn unsettle(&mut self) {
        self.settled = None;
    }

    pub(super) fn follow(
        &mut self,
        dom: &cambium_rootstock::WindowDom<'_>,
        snapshot: &mut LiverySnapshot,
        scale: f32,
        element_scroll: &HashMap<DomNodeId, (f32, f32)>,
        viewport_scroll: (f32, f32),
        viewport: (u32, u32),
    ) -> bool {
        if self.settled.as_ref().is_some_and(|settled| {
            settled.at == self.at
                && settled.focused == self.focused
                && settled.focus_shows == self.focus_shows
                && settled.viewport_scroll == viewport_scroll
                && settled.element_scroll == *element_scroll
        }) {
            return false;
        }
        self.over = self.at.and_then(|(x, y)| {
            snapshot_hit_test(
                dom,
                snapshot,
                x / scale,
                y / scale,
                element_scroll,
                viewport_scroll,
                viewport,
            )
        });
        self.settled = Some(Settled {
            at: self.at,
            focused: self.focused,
            focus_shows: self.focus_shows,
            viewport_scroll,
            element_scroll: element_scroll.clone(),
        });
        let interaction = cambium_rootstock::Interaction {
            hovered: self.over,
            focused: self.focused,
            focus_shows: self.focus_shows,
            ..Default::default()
        };
        snapshot.interact(dom, interaction)
    }
}

impl RetainedLayout {
    pub(crate) fn point_at(&mut self, dom: &ScriptedDom, at: Option<(f32, f32)>) -> bool {
        self.pointer.place(at);
        if self.has_current_snapshot(dom) {
            let root = self.root.unwrap_or_else(|| dom.document());
            self.follow_pointer(&cambium_rootstock::WindowDom::new(dom, root))
        } else {
            !self.pointer.is_away()
        }
    }

    pub(crate) fn set_focused(&mut self, node: Option<DomNodeId>, shows: bool) {
        self.pointer.focus(node, shows);
    }

    #[cfg(test)]
    pub(crate) fn focus_ring(&self) -> Option<DomNodeId> {
        self.pointer.ringed()
    }

    pub(super) fn follow_pointer(&mut self, view: &cambium_rootstock::WindowDom<'_>) -> bool {
        let viewport = self.logical();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        let restyled = self.pointer.follow(
            view,
            snapshot,
            self.scale,
            &self.element_scroll,
            self.viewport_scroll,
            viewport,
        );
        if restyled {
            self.drop_drawings();
        }
        restyled
    }
}

impl RetainedSubtreeLayout {
    pub(crate) fn pointer_is_away(&self) -> bool {
        self.pointer.is_away()
    }

    pub(crate) fn set_focused(&mut self, node: Option<DomNodeId>, shows: bool) {
        self.pointer.focus(node, shows);
    }

    #[cfg(test)]
    pub(crate) fn focus_ring(&self) -> Option<DomNodeId> {
        self.pointer.ringed()
    }

    pub(crate) fn point_at(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        (w, h): (u32, u32),
        at: Option<(f32, f32)>,
    ) -> (Option<DomNodeId>, bool) {
        self.pointer.place(at);
        let changed = self.ensure(dom, root, sheet, w, h);
        (self.pointer.over(), changed)
    }
}
