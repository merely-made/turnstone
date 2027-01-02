use super::*;

impl RetainedLayout {
    pub fn new() -> Self {
        Self {
            inline_leaves: HashMap::new(),
            native_sources: HashMap::new(),
            native_paint: None,
            focus_highlight: None,
            inline_scroll_root: None,
            inline_bar: None,
            root: None,
            changes: Changes::default(),
            pointer: Pointer::default(),
            inline: None,
            snapshot: None,
            size: (0, 0),
            scale: 1.0,
            laid_at: 1.0,
            rebuilds: 0,
            viewport_scroll: (0.0, 0.0),
            element_scroll: HashMap::new(),
            projections: std::cell::RefCell::new(HashMap::new()),
        }
    }

    pub(crate) fn new_at(root: Option<DomNodeId>) -> Self {
        Self {
            root,
            ..Self::new()
        }
    }

    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.scale = clean_scale(scale);
    }

    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }

    pub(super) fn logical(&self) -> (u32, u32) {
        logical_size(self.size, self.scale)
    }

    pub(super) fn physical(&self, (x, y, w, h): NodeRect) -> NodeRect {
        let scale = self.scale;
        (x * scale, y * scale, w * scale, h * scale)
    }

    pub(crate) fn bind_inline(
        &mut self,
        layout: &InlineLayoutHandle,
        mount: &cambium::RetainedMount,
    ) {
        let owner = mount.node();
        let handle = mount.dom();
        let mut dom = handle.borrow_mut();
        let root = dom
            .dom_children(owner)
            .find(|node| !dom.has_class(*node, "turnstone-pane-scrollbars"));
        let bar = dom
            .dom_children(owner)
            .find(|node| dom.has_class(*node, "turnstone-pane-scrollbars"));
        let bar = bar.unwrap_or_else(|| {
            let node = dom.create_element(cambium::html_qual("custom-leaf"));
            dom.set_attribute(
                node,
                cambium::attr_qual("class"),
                "turnstone-pane-scrollbars",
            );
            let key = dom.opaque_id(node).to_string();
            dom.set_attribute(node, cambium::attr_qual("key"), &key);
            dom.set_attribute(
                node,
                cambium::attr_qual("style"),
                "position:absolute;left:0;top:0;width:100%;height:100%;pointer-events:none;",
            );
            dom.append_child(owner, node);
            node
        });
        self.inline_scroll_root = root;
        self.inline_bar = Some(bar);
        self.inline = Some((std::rc::Rc::downgrade(layout), owner));
        self.drop_snapshot();
    }

    pub(crate) fn unbind_inline(&mut self) {
        self.inline = None;
        self.drop_snapshot();
    }

    fn drop_snapshot(&mut self) {
        self.snapshot = None;
        self.drop_drawings();
    }

    pub(super) fn drop_drawings(&mut self) {
        self.projections.get_mut().clear();
        self.native_paint = None;
    }

    pub(crate) fn note_changes(&mut self, dom: &ScriptedDom) {
        if self.snapshot.is_some() {
            self.changes.note(dom);
        }
    }

    pub(super) fn sheet(&self) -> String {
        self.snapshot
            .as_ref()
            .map_or_else(String::new, |snapshot| snapshot.sheet().to_owned())
    }

    pub(crate) fn set_native_sources(&mut self, sources: HashMap<u64, Vec<PaintCmd>>) {
        if self.native_paint.is_some()
            && (self.native_sources.len() != sources.len()
                || sources.iter().any(|(node, current)| {
                    !self.native_sources.get(node).is_some_and(|previous| {
                        previous.len() == current.len()
                            && previous.iter().zip(current).all(|(a, b)| match (a, b) {
                                (
                                    PaintCmd::DrawExternalTexture(a),
                                    PaintCmd::DrawExternalTexture(b),
                                ) => {
                                    a.texture_key == b.texture_key
                                        && a.placement == b.placement
                                        && a.opacity == b.opacity
                                },
                                _ => a == b,
                            })
                    })
                }))
        {
            self.native_paint = None;
        }
        self.native_sources = sources;
    }

    pub(crate) fn focus_highlight(&self) -> Option<DomNodeId> {
        self.focus_highlight
    }

    pub(crate) fn set_focus_highlight(&mut self, node: Option<DomNodeId>) {
        if self.focus_highlight != node {
            self.focus_highlight = node;
            self.native_paint = None;
        }
    }

    pub(crate) fn native_source_command(
        &self,
        dom: &ScriptedDom,
        owner: DomNodeId,
        key: u64,
        generation: u64,
        source: crate::surface::Rect,
    ) -> Option<PaintCmd> {
        let fragment = self.snapshot.as_ref()?.fragments().get(owner)?;
        let (painted_x, painted_y, _, _) = self.painted_rect(dom, owner)?;
        let scale = self.scale;
        let x = fragment.x + (source.x - painted_x) / scale;
        let y = fragment.y + (source.y - painted_y) / scale;
        Some(PaintCmd::DrawExternalTexture(
            paint_list_api::ExternalTextureItem {
                placement: paint_list_api::CommonPlacement::new(paint_list_api::LayoutRect::new(
                    paint_list_api::LayoutPoint::new(x, y),
                    paint_list_api::LayoutPoint::new(x + source.w / scale, y + source.h / scale),
                )),
                texture_key: key,
                opacity: 1.0,
                content_generation: Some(generation),
            },
        ))
    }

    pub(crate) fn scroll_stamp(&self) -> Vec<(u64, u32, u32)> {
        let mut rows = self
            .element_scroll
            .iter()
            .map(|(node, (x, y))| (node.raw(), x.to_bits(), y.to_bits()))
            .collect::<Vec<_>>();
        rows.sort_unstable();
        rows
    }

    pub(crate) fn viewport_scroll(&self) -> (f32, f32) {
        self.viewport_scroll
    }

    pub(crate) fn selector_point(
        &self,
        dom: &ScriptedDom,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        if !self.has_current_snapshot(dom) {
            return Err("retained selector snapshot is unavailable or stale");
        }
        let mut point = None;
        for node in self.matching_nodes(dom, selector) {
            if let Some((x, y, width, height)) = self.visible_rect(dom, node)
                && width > 0.0 && height > 0.0
            {
                if point.is_some() {
                    return Err("multiple visible body targets match");
                }
                point = Some((x + width / 2.0, y + height / 2.0));
            }
        }
        Ok(point)
    }

    pub(crate) fn first_selector_point(
        &self,
        dom: &ScriptedDom,
        selector: &taproot::Selector,
    ) -> Option<(f32, f32)> {
        self.matching_nodes(dom, selector)
            .into_iter()
            .filter_map(|node| self.visible_rect(dom, node))
            .find(|(_, _, width, height)| *width > 0.0 && *height > 0.0)
            .map(|(x, y, width, height)| (x + width / 2.0, y + height / 2.0))
    }

    pub(crate) fn editable_focus(&self, dom: &ScriptedDom, focus: Option<DomNodeId>) -> bool {
        let Some(focus) = focus else {
            return false;
        };
        let Some(projection) = self.document_projection(dom, Some(focus)) else {
            return false;
        };
        projection.nodes().iter().any(|node| {
            node.id.get() == dom.opaque_id(focus)
                && node.state.editable
                && !node.state.disabled
                && !node.state.hidden
                && !node.state.read_only
        })
    }

    pub(crate) fn cursor_area(
        &self,
        dom: &ScriptedDom,
        focus: Option<DomNodeId>,
    ) -> Option<NodeRect> {
        let focus = focus?;
        if !self.editable_focus(dom, Some(focus)) {
            return None;
        }
        let mut caret = None;
        walk_dom(dom, focus, &mut |node| {
            if dom.has_class(node, cambium::FIELD_CARET_CLASS) {
                caret = Some(node);
            }
        });
        self.visible_rect(dom, caret.unwrap_or(focus))
    }

    pub(super) fn inline_target(&self) -> Option<(InlineLayoutHandle, DomNodeId)> {
        let (layout, owner) = self.inline.as_ref()?;
        Some((layout.upgrade()?, *owner))
    }

    pub(super) fn inline_hit(&self, dom: &mut ScriptedDom, x: f32, y: f32) -> Option<DomNodeId> {
        let (layout, owner) = self.inline_target()?;
        let mut layout = layout.borrow_mut();
        let sheet = layout.sheet();
        let (w, h) = layout.size;
        layout.ensure(dom, &sheet, w, h);
        let (left, top, width, height) = layout.painted_rect(dom, owner)?;
        let (visible_x, visible_y, visible_w, visible_h) = layout.visible_rect(dom, owner)?;
        let global = (left + x, top + y);
        if x < 0.0
            || y < 0.0
            || x >= width
            || y >= height
            || global.0 < visible_x
            || global.1 < visible_y
            || global.0 >= visible_x + visible_w
            || global.1 >= visible_y + visible_h
        {
            return None;
        }
        let hit = layout.hit_test(dom, &sheet, w, h, global.0, global.1)?;
        cambium_rootstock::WindowDom::new(dom, owner)
            .contains(hit)
            .then_some(hit)
    }

    #[cfg(test)]
    pub fn rebuilds(&self) -> u32 {
        self.rebuilds
    }

    pub fn document_projection(
        &self,
        dom: &ScriptedDom,
        focus: Option<DomNodeId>,
    ) -> Option<document_session_api::DocumentA11yProjection> {
        if let Some((layout, owner)) = self.inline_target() {
            return layout.borrow().document_projection_at(dom, owner, focus);
        }
        self.document_projection_at(dom, self.root.unwrap_or_else(|| dom.document()), focus)
    }

    pub(crate) fn has_current_snapshot(&self, dom: &ScriptedDom) -> bool {
        if let Some((layout, _)) = self.inline_target() {
            return layout.borrow().has_current_snapshot(dom);
        }
        self.snapshot.is_some() && self.changes.none_since(dom)
    }

    pub(crate) fn matching_nodes(
        &self,
        dom: &ScriptedDom,
        selector: &taproot::Selector,
    ) -> Vec<DomNodeId> {
        if !self.has_current_snapshot(dom) {
            return Vec::new();
        }
        if let taproot::Match::Class(_) = &selector.matcher {
            return taproot::matching_classes(dom, selector);
        }
        self.document_projection(dom, None)
            .map(|projection| {
                taproot::matching_prefer_exact_with_projection(dom, selector, &projection)
            })
            .unwrap_or_default()
    }

    pub(super) fn document_projection_at(
        &self,
        dom: &ScriptedDom,
        root: DomNodeId,
        focus: Option<DomNodeId>,
    ) -> Option<document_session_api::DocumentA11yProjection> {
        self.shared_projection_at(dom, root, focus)
            .map(|projection| (*projection).clone())
    }

    pub(crate) fn shared_projection_at(
        &self,
        dom: &ScriptedDom,
        root: DomNodeId,
        focus: Option<DomNodeId>,
    ) -> Option<std::rc::Rc<document_session_api::DocumentA11yProjection>> {
        self.snapshot.as_ref()?;
        let (base, pending) = dom.pending_mutations();
        let key = ProjectionKey {
            dom: base + pending.len() as u64,
            focus,
            scale: self.scale.to_bits(),
            viewport_scroll: (
                self.viewport_scroll.0.to_bits(),
                self.viewport_scroll.1.to_bits(),
            ),
            element_scroll: self.scroll_stamp(),
        };
        if let Some(memo) = self.projections.borrow().get(&root)
            && memo.key == key
        {
            return Some(memo.projection.clone());
        }
        let projection = std::rc::Rc::new(self.fresh_projection_at(dom, root, focus)?);
        self.projections.borrow_mut().insert(
            root,
            ProjectionMemo {
                key,
                projection: projection.clone(),
            },
        );
        Some(projection)
    }

    pub(super) fn fresh_projection_at(
        &self,
        dom: &ScriptedDom,
        root: DomNodeId,
        focus: Option<DomNodeId>,
    ) -> Option<document_session_api::DocumentA11yProjection> {
        use document_session_api::{
            DocumentA11yAction, DocumentA11yBounds, DocumentA11yProjection,
        };
        let snapshot = self.snapshot.as_ref()?;
        let scoped = cambium_rootstock::WindowDom::new(dom, root);
        let projected =
            genet_render::document_a11y_projection(&scoped, snapshot.fragments(), focus, 0);
        let mut nodes = projected.nodes().to_vec();
        let indices: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.get(), index))
            .collect();
        let owner =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        genet_livery::walk_translated_geometry(
            &owner,
            snapshot.styles(),
            snapshot.fragments(),
            &self.element_scroll,
            |node, geometry| {
                #[cfg(test)]
                super::projection_work_tests::geometry_visit();
                #[cfg(test)]
                super::projection_work_tests::semantic_probe();
                let Some(&index) = indices.get(&dom.opaque_id(node)) else {
                    return;
                };
                let semantic = &mut nodes[index];
                // Views mark what takes the focus. HTML alone only knows native controls.
                let focuses = dom
                    .attribute(
                        node,
                        &Namespace::default(),
                        &LocalName::from(cambium::FOCUSABLE_ATTRIBUTE),
                    )
                    .is_some();
                if focuses
                    && !semantic.state.disabled
                    && !semantic.actions.contains(&DocumentA11yAction::Focus)
                {
                    semantic.actions.push(DocumentA11yAction::Focus);
                }
                if semantic.role == document_session_api::DocumentA11yRole::TextField {
                    if let Some(value) = dom.attribute(
                        node,
                        &Namespace::default(),
                        &LocalName::from("data-cambium-text-value"),
                    ) {
                        semantic.value = Some(value.to_owned());
                        semantic.state.editable =
                            !semantic.state.disabled && !semantic.state.read_only;
                        semantic.state.multiline |= dom.attribute(
                            node,
                            &Namespace::default(),
                            &LocalName::from("aria-multiline"),
                        ) == Some("true");
                    }
                }
                semantic.state.hidden |= snapshot
                    .styles()
                    .computed_style(node, "visibility")
                    .is_some_and(|value| matches!(value.as_str(), "hidden" | "collapse"));
                semantic.bounds = geometry
                    .border_rect
                    .map(|(x, y, width, height)| {
                        self.physical((
                            x - self.viewport_scroll.0,
                            y - self.viewport_scroll.1,
                            width,
                            height,
                        ))
                    })
                    .map(|(x, y, width, height)| DocumentA11yBounds {
                        x,
                        y,
                        width,
                        height,
                    });
            },
        );
        Some(DocumentA11yProjection::new(
            projected.revision(),
            projected.support().clone(),
            projected.root(),
            nodes,
        ))
    }

    pub fn accessibility_tree(
        &self,
        dom: &ScriptedDom,
        focus: Option<DomNodeId>,
    ) -> Option<(accesskit::TreeUpdate, HashMap<accesskit::NodeId, DomNodeId>)> {
        let projected = self.document_projection(dom, focus)?;
        Some(Self::lower_accessibility(dom, projected))
    }

    pub(crate) fn lower_accessibility(
        dom: &ScriptedDom,
        projected: document_session_api::DocumentA11yProjection,
    ) -> (accesskit::TreeUpdate, HashMap<accesskit::NodeId, DomNodeId>) {
        let semantic_ids: std::collections::HashSet<_> =
            projected.nodes().iter().map(|node| node.id.get()).collect();
        let mut action_map = HashMap::new();
        walk_dom(dom, dom.document(), &mut |node| {
            let id = dom.opaque_id(node);
            #[cfg(test)]
            super::projection_work_tests::semantic_probe();
            if semantic_ids.contains(&id) {
                action_map.insert(accesskit::NodeId(id), node);
            }
        });
        let mut update = genet_render::accesskit_tree_from_projection(projected);
        for (id, node) in &mut update.nodes {
            if let Some(&dom_node) = action_map.get(id)
                && let Some(key) = crate::ui::authored_dom_key(dom, dom_node)
            {
                node.set_author_id(key);
            }
        }
        (update, action_map)
    }

    pub fn painted_rect(&self, dom: &ScriptedDom, node: DomNodeId) -> Option<NodeRect> {
        if let Some((layout, owner)) = self.inline_target() {
            if !cambium_rootstock::WindowDom::new(dom, owner).contains(node) {
                return None;
            }
            let layout = layout.borrow();
            let (ox, oy, _, _) = layout.painted_rect(dom, owner)?;
            let (x, y, w, h) = layout.painted_rect(dom, node)?;
            return Some((x - ox, y - oy, w, h));
        }
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        snapshot_node_rect(
            &scoped,
            self.snapshot.as_ref()?,
            node,
            &self.element_scroll,
            self.viewport_scroll,
        )
        .map(|rect| self.physical(rect))
    }
}
