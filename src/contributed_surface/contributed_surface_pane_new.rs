use super::*;

impl ContributedSurfacePane {
    pub fn new(
        pane_kind: PaneKindId,
        source: PaneSource,
        session: Box<dyn RetainedSurfaceSession>,
        stylesheet: impl Into<String>,
    ) -> Self {
        let dom = session.dom();
        Self {
            generation: 0,
            pane_kind,
            source,
            dom,
            session,
            layout: RetainedLayout::new(),
            rendered_leaves: sprigging::RenderedLeaves::new(),
            scroll: PaneScroll::new(),
            stylesheet: format!(
                "{} {} {} {}",
                crate::ui::CAMBIUM_SHEET,
                crate::ui::FOCUS_CSS,
                UNAVAILABLE_SURFACE_CSS,
                stylesheet.into()
            ),
            viewport: (0, 0, 1.0),
            hover: None,
            mouse_gesture: None,
            click_slop: crate::shell::window_input::click_slop(
                std::env::var("TURNSTONE_CLICK_SLOP_PX").ok().as_deref(),
            ),
        }
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn document_projection(
        &self,
    ) -> Option<document_session_api::DocumentA11yProjection> {
        self.layout
            .document_projection(&self.dom.borrow(), self.session.focus())
    }

    pub(crate) fn painted_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        self.layout.painted_rect(&self.dom.borrow(), node)
    }

    pub(crate) fn visible_rect(&self, node: NodeId) -> Option<(f32, f32, f32, f32)> {
        self.layout.visible_rect(&self.dom.borrow(), node)
    }

    pub(crate) fn reveal(&mut self, node: NodeId) -> bool {
        self.layout
            .reveal(&self.dom.borrow(), node, &mut self.scroll)
    }

    pub fn descriptor(&self) -> &SurfaceDescriptor {
        self.session.descriptor()
    }

    pub fn matches(&self, pane_kind: &PaneKindId, source: &PaneSource) -> bool {
        &self.pane_kind == pane_kind && &self.source == source
    }

    pub fn availability(&self) -> SurfaceAvailability {
        self.session.availability()
    }

    pub fn session(&self) -> &dyn RetainedSurfaceSession {
        self.session.as_ref()
    }

    pub fn session_mut(&mut self) -> &mut dyn RetainedSurfaceSession {
        self.session.as_mut()
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }

    pub fn stylesheet(&self) -> &str {
        &self.stylesheet
    }

    pub fn scroll(&self) -> &PaneScroll {
        &self.scroll
    }

    pub fn scroll_mut(&mut self) -> &mut PaneScroll {
        &mut self.scroll
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub fn hover_target(&self) -> Option<NodeId> {
        self.hover
    }

    pub fn layout(&self) -> &RetainedLayout {
        &self.layout
    }

    pub(crate) fn accessibility_tree(
        &self,
    ) -> Option<(accesskit::TreeUpdate, HashMap<accesskit::NodeId, NodeId>)> {
        self.accessibility_tree_observing(|_| {})
    }

    pub(crate) fn accessibility_tree_observing(
        &self,
        observe: impl FnOnce(&document_session_api::DocumentA11yProjection),
    ) -> Option<(accesskit::TreeUpdate, HashMap<accesskit::NodeId, NodeId>)> {
        let projection = self.document_projection()?;
        observe(&projection);
        let dom = self.session.dom();
        let dom = dom.borrow();
        let (mut tree, nodes) = RetainedLayout::lower_accessibility(&dom, projection);
        self.describe_leaves(&dom, &mut tree, &nodes);
        Some((tree, nodes))
    }

    pub(crate) fn accessibility_focus(&self) -> Option<NodeId> {
        self.session.focus()
    }

    pub(crate) fn accepts_text(&self) -> bool {
        self.layout
            .editable_focus(&self.dom.borrow(), self.session.focus())
    }

    pub(crate) fn field_holds_lines(&self) -> bool {
        self.session
            .focus()
            .is_some_and(|field| crate::ui::field_holds_lines(&self.dom.borrow(), field))
    }

    pub(crate) fn ime_cursor_area(&self) -> Option<(f32, f32, f32, f32)> {
        self.layout
            .cursor_area(&self.dom.borrow(), self.session.focus())
    }

    pub fn scene(&mut self, width: u32, height: u32, scale_factor: f32) -> netrender::Scene {
        let scale_factor = crate::ui::clean_scale(scale_factor);
        self.viewport = (width, height, scale_factor);
        self.sync_viewport();
        self.layout.set_focused(self.focused_leaf(), true);
        let dom = self.session.dom();
        let mut dom = dom.borrow_mut();
        self.layout.scene_scrolled_with_leaves(
            &mut dom,
            &self.stylesheet,
            (width, height),
            &mut self.scroll,
            self.session
                .leaves()
                .map(|registry| (registry, &mut self.rendered_leaves)),
        )
    }

    pub(crate) fn refresh_viewport(&mut self) -> bool {
        self.sync_viewport()
    }

    pub(crate) fn poll(&mut self) -> bool {
        let effects = self.session.poll();
        matches!(self.apply(effects), SurfaceRequest::Redraw)
    }

    fn sync_viewport(&mut self) -> bool {
        let (width, height, scale_factor) = self.viewport;
        if width == 0 || height == 0 {
            return false;
        }
        self.layout.set_scale(scale_factor);
        let effects = self.session.sync_viewport(SurfaceViewport {
            width: width as f32 / scale_factor,
            height: height as f32 / scale_factor,
            scale_factor,
        });
        matches!(self.apply(effects), SurfaceRequest::Redraw)
    }

    pub(super) fn logical(&self, x: f32, y: f32) -> ((f32, f32), (f32, f32)) {
        let (width, height, scale) = self.viewport;
        (
            (x / scale, y / scale),
            (width as f32 / scale, height as f32 / scale),
        )
    }

    pub fn hit_test(&mut self, x: f32, y: f32) -> Option<NodeId> {
        let (width, height, _) = self.viewport;
        let dom = self.session.dom();
        let mut dom = dom.borrow_mut();
        self.layout.hit_test_scrolled(
            &mut dom,
            &self.stylesheet,
            width,
            height,
            x,
            y,
            &self.scroll,
        )
    }

    pub fn click(&mut self, x: f32, y: f32) -> SurfaceRequest {
        let Some(hit) = self.hit_test(x, y) else {
            return SurfaceRequest::None;
        };
        self.dispatch(ResolvedSurfaceEvent::Click {
            target: hit,
            event: PointerClick::at(self.logical(x, y).0),
        })
    }

    pub(crate) fn mouse_press(&mut self, x: f32, y: f32) -> SurfaceRequest {
        if self.mouse_gesture.is_some() {
            self.mouse_cancel(x, y);
        }
        if let Some(request) = self.leaf_press(x, y) {
            return request;
        }
        self.mouse_gesture = self.hit_test(x, y).map(|target| (target, (x, y), false));
        self.pointer_down(x, y)
    }

    pub(crate) fn mouse_move(&mut self, x: f32, y: f32) -> SurfaceRequest {
        if let Some(request) = self.leaf_move(x, y) {
            return request;
        }
        if let Some((_, origin, moved)) = &mut self.mouse_gesture {
            *moved |= (origin.0 - x).hypot(origin.1 - y) > self.click_slop;
        }
        self.pointer_move(x, y)
    }

    pub(crate) fn mouse_release(&mut self, x: f32, y: f32) -> SurfaceRequest {
        if let Some(request) = self.leaf_release(x, y) {
            return request;
        }
        let gesture = self.mouse_gesture.take();
        let pointer = self.pointer_up(x, y);
        let click = match gesture {
            Some((target, _, false)) if self.hit_test(x, y) == Some(target) => self.click(x, y),
            _ => SurfaceRequest::None,
        };
        if pointer == SurfaceRequest::Redraw || click == SurfaceRequest::Redraw {
            SurfaceRequest::Redraw
        } else {
            SurfaceRequest::None
        }
    }

    pub(crate) fn mouse_cancel(&mut self, x: f32, y: f32) -> SurfaceRequest {
        self.mouse_gesture = None;
        self.cancel_leaf(sprigging::CancelReason::CaptureLost)
            .unwrap_or_else(|| self.pointer_cancel(x, y))
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) -> SurfaceRequest {
        self.pointer(PointerPhase::Down, x, y, true)
    }

    pub fn pointer_move(&mut self, x: f32, y: f32) -> SurfaceRequest {
        self.pointer(PointerPhase::Move, x, y, false)
    }

    pub fn pointer_up(&mut self, x: f32, y: f32) -> SurfaceRequest {
        self.pointer(PointerPhase::Up, x, y, false)
    }

    pub fn pointer_cancel(&mut self, x: f32, y: f32) -> SurfaceRequest {
        self.pointer(PointerPhase::Cancel, x, y, false)
    }

    pub(super) fn pointer(
        &mut self,
        phase: PointerPhase,
        x: f32,
        y: f32,
        resolve_target: bool,
    ) -> SurfaceRequest {
        let (local, size) = self.logical(x, y);
        let event = PointerEvent::new(phase, local, size);
        if resolve_target {
            let Some(hit) = self.hit_test(x, y) else {
                return SurfaceRequest::None;
            };
            let Some(target) = self.session.pointer_target(hit) else {
                return SurfaceRequest::None;
            };
            self.dispatch(ResolvedSurfaceEvent::PointerDown { target, event })
        } else {
            self.dispatch(match phase {
                PointerPhase::Move => ResolvedSurfaceEvent::PointerMove(event),
                PointerPhase::Up | PointerPhase::Cancel => ResolvedSurfaceEvent::PointerUp(event),
                PointerPhase::Down => unreachable!("down is resolved above"),
            })
        }
    }

    pub fn hover(&mut self, phase: HoverPhase, x: f32, y: f32) -> SurfaceRequest {
        let (local, size) = self.logical(x, y);
        let leaving = matches!(phase, HoverPhase::Leave);
        let target = match phase {
            HoverPhase::Leave => self.hover.take(),
            HoverPhase::Enter | HoverPhase::Move => self
                .hit_test(x, y)
                .and_then(|hit| self.session.hover_target(hit)),
        };
        let Some(target) = target else {
            return SurfaceRequest::None;
        };
        if !leaving {
            self.hover = Some(target);
        }
        self.dispatch(ResolvedSurfaceEvent::Hover {
            target,
            event: HoverEvent::new(phase, local, size),
        })
    }

    pub fn wheel(&mut self, dx: f32, dy: f32, x: f32, y: f32) -> SurfaceRequest {
        let (local, size) = self.logical(x, y);
        let scale = self.viewport.2;
        let hit = self.hit_test(x, y);
        if let Some(request) = hit.and_then(|hit| self.leaf_wheel(hit, (dx, dy), (x, y))) {
            return request;
        }
        let target = hit.and_then(|hit| self.session.wheel_target(hit));
        if let Some(target) = target {
            return self.dispatch(ResolvedSurfaceEvent::Wheel {
                target,
                event: WheelEvent::new((dx / scale, dy / scale), local, size),
            });
        }
        self.scroll.nudge(dx, dy);
        SurfaceRequest::Redraw
    }

    pub fn key(&mut self, event: KeyEvent) -> SurfaceRequest {
        self.leaf_key(&event)
            .unwrap_or_else(|| self.dispatch(ResolvedSurfaceEvent::Key(event)))
    }

    pub fn focus(&mut self, node: Option<NodeId>) -> SurfaceRequest {
        let effects = self.session.set_focus(node);
        self.apply(effects)
    }

    pub fn focus_at(&mut self, x: f32, y: f32) -> SurfaceRequest {
        let target = self
            .hit_test(x, y)
            .and_then(|hit| self.session.pointer_target(hit));
        self.focus(target)
    }

    pub fn focus_traverse(&mut self, forward: bool) -> SurfaceRequest {
        let previous = self.session.focus();
        let effects = self.session.focus_traverse(forward);
        if let Some(current) = self.session.focus().filter(|node| Some(*node) != previous) {
            self.reveal(current);
        }
        self.apply(effects)
    }

    fn document_action(
        action: accesskit::Action,
    ) -> Option<document_session_api::DocumentA11yAction> {
        use document_session_api::DocumentA11yAction;
        match action {
            accesskit::Action::Click => Some(DocumentA11yAction::Click),
            accesskit::Action::Focus => Some(DocumentA11yAction::Focus),
            _ => None,
        }
    }

    /// Lint asks only about advertised actions. A mounted leaf has its own
    /// semantic input route. Delivery still checks the current offer.
    pub(crate) fn routes_accessibility_action(
        &self,
        node: NodeId,
        action: accesskit::Action,
    ) -> bool {
        Self::document_action(action).is_some() || self.is_leaf(node)
    }

    pub(crate) fn accessibility_action(
        &mut self,
        action: accesskit::Action,
        node: NodeId,
        data: Option<accesskit::ActionData>,
    ) -> Option<SurfaceRequest> {
        let Some(required) = Self::document_action(action) else {
            return self.leaf_access(node, action, data);
        };
        let projected = self.document_projection()?;
        let dom = self.dom.borrow();
        let Some(semantic) = projected.nodes().iter().find(|candidate| {
            candidate.id.get() == layout_dom_api::LayoutDom::opaque_id(&*dom, node)
        }) else {
            return None;
        };
        if semantic.state.hidden || semantic.state.disabled || !semantic.actions.contains(&required)
        {
            return None;
        }
        drop(dom);
        match action {
            accesskit::Action::Click => Some(self.dispatch(ResolvedSurfaceEvent::Click {
                target: node,
                event: PointerClick::at((0.0, 0.0)),
            })),
            accesskit::Action::Focus => Some(self.focus(Some(node))),
            _ => None,
        }
    }

    pub(super) fn dispatch(&mut self, event: ResolvedSurfaceEvent) -> SurfaceRequest {
        let effects = self.session.dispatch(event);
        self.apply(effects)
    }

    pub(super) fn apply(&mut self, effects: Vec<SurfaceEffect>) -> SurfaceRequest {
        let redraw = effects
            .iter()
            .any(|effect| matches!(effect, SurfaceEffect::Redraw));
        if redraw {
            SurfaceRequest::Redraw
        } else {
            SurfaceRequest::None
        }
    }
}
