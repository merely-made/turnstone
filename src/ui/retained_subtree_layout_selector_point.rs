// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl RetainedSubtreeLayout {
    /// `node`'s visible box from the last layout, in layout pixels.
    pub(crate) fn node_rect(
        &self,
        dom: &ScriptedDom,
        root: DomNodeId,
        node: DomNodeId,
    ) -> Option<NodeRect> {
        snapshot_visible_rect(
            &SubtreeView::new(dom, root),
            self.snapshot.as_ref()?,
            node,
            &self.element_scroll,
            (0.0, 0.0),
            logical_size(self.size, self.scale),
        )
    }

    #[cfg(windows)]
    pub(crate) fn frame_control_rect(
        &self,
        dom: &ScriptedDom,
        root: DomNodeId,
        node: DomNodeId,
    ) -> Option<NodeRect> {
        let view = SubtreeView::new(dom, root);
        let snapshot = self.snapshot.as_ref()?;
        let viewport = logical_size(self.size, self.scale);
        let rect = snapshot_visible_rect(
            &view,
            snapshot,
            node,
            &self.element_scroll,
            (0.0, 0.0),
            viewport,
        )?;
        // The Win32 non-client handler bypasses normal pointer dispatch. Withdraw
        // the Snap target if another retained surface covers the button.
        let hit = snapshot_hit_test(
            &view,
            snapshot,
            rect.0 + rect.2 / 2.0,
            rect.1 + rect.3 / 2.0,
            &self.element_scroll,
            (0.0, 0.0),
            viewport,
        )?;
        std::iter::successors(Some(hit), |hit| view.parent(*hit))
            .any(|hit| hit == node)
            .then_some(rect)
    }

    pub(crate) fn selector_point(
        &self,
        dom: &ScriptedDom,
        root: DomNodeId,
        selector: &taproot::Selector,
    ) -> Option<(f32, f32)> {
        let (base, pending) = dom.pending_mutations();
        if self.dirty || self.mutation_cursor != base + pending.len() as u64 {
            return None;
        }
        let snapshot = self.snapshot.as_ref()?;
        let scoped = cambium_rootstock::WindowDom::new(dom, root);
        let nodes = if matches!(selector.matcher, taproot::Match::Class(_)) {
            taproot::matching_classes(dom, selector)
        } else {
            let projection =
                genet_render::document_a11y_projection(&scoped, &snapshot.fragments, None, 0);
            taproot::matching_prefer_exact_with_projection(dom, selector, &projection)
        };
        let view = SubtreeView::new(dom, root);
        let mut point = None;
        for node in nodes.into_iter().filter(|node| scoped.contains(*node)) {
            let Some((x, y, w, h)) = snapshot_visible_rect(
                &view,
                snapshot,
                node,
                &self.element_scroll,
                (0.0, 0.0),
                logical_size(self.size, self.scale),
            ) else {
                continue;
            };
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            if point.is_some() {
                return None;
            }
            point = Some(((x + w / 2.0) * self.scale, (y + h / 2.0) * self.scale));
        }
        point
    }

    pub fn new() -> Self {
        Self {
            snapshot: None,
            size: (0, 0),
            scale: 1.0,
            laid_at: 1.0,
            sheet: String::new(),
            dirty: true,
            rebuilds: 0,
            mutation_cursor: 0,
            element_scroll: HashMap::new(),
        }
    }

    /// Compose this root at `scale`, as [`RetainedLayout::set_scale`].
    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.scale = clean_scale(scale);
    }

    /// How many full cascades this root has paid for.
    ///
    /// Expected to reach 1 and stay there while the chrome is merely being
    /// repainted, rising when its DOM changes, its window resizes, or the
    /// appearance sheet is replaced.
    pub fn rebuilds(&self) -> u32 {
        self.rebuilds
    }

    /// Mark this root's layout stale. Called by the owner after it has
    /// drained the shared DOM and found the batch non-empty.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    pub(super) fn ensure(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
    ) {
        let (base, pending) = dom.pending_mutations();
        let revision = base + pending.len() as u64;
        let resized = self.size != (w, h) || self.laid_at != self.scale;
        let resheeted = self.sheet != sheet;
        if self.snapshot.is_some()
            && !self.dirty
            && !resized
            && !resheeted
            && self.mutation_cursor == revision
        {
            return;
        }
        // DOM replacement and resizes can invalidate both the owner and its
        // extent; return to the start instead of retaining a stale offset.
        self.element_scroll.clear();
        self.rebuilds = self.rebuilds.saturating_add(1);
        tracing::debug!(
            dirty = self.dirty,
            resized,
            resheeted,
            rebuilds = self.rebuilds,
            "chrome subtree layout rebuilt"
        );
        // The text system survives the rebuild; throwing it away would
        // discard the shaping caches that make a rebuild affordable.
        let text = self
            .snapshot
            .take()
            .map_or_else(TextSystem::new, |snapshot| snapshot.text);
        let view = SubtreeView::new(dom, root);
        let (lw, lh) = logical_size((w, h), self.scale);
        self.snapshot = Some(build_livery_snapshot(&view, sheet, lw, lh, text));
        self.size = (w, h);
        self.laid_at = self.scale;
        self.sheet = sheet.to_string();
        self.dirty = false;
        self.mutation_cursor = revision;
    }

    /// Visible semantic nodes from the same fragments that paint and hit-test this root.
    pub(crate) fn visible_accessibility_nodes(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
        focus: Option<DomNodeId>,
    ) -> Option<(
        Vec<(accesskit::NodeId, accesskit::Node)>,
        HashMap<accesskit::NodeId, DomNodeId>,
        u64,
    )> {
        self.ensure(dom, root, sheet, w, h);
        let snapshot = self.snapshot.as_ref()?;
        let scoped = cambium_rootstock::WindowDom::new(dom, root);
        let projected =
            genet_render::document_a11y_projection(&scoped, &snapshot.fragments, focus, 0);
        let (mut update, map) = RetainedLayout::lower_accessibility(dom, projected);
        let view = SubtreeView::new(dom, root);
        let viewport = logical_size(self.size, self.scale);
        update.nodes.retain_mut(|(id, node)| {
            let Some(dom_node) = map.get(id) else {
                return false;
            };
            let Some((x, y, w, h)) = snapshot_visible_rect(
                &view,
                snapshot,
                *dom_node,
                &self.element_scroll,
                (0.0, 0.0),
                viewport,
            ) else {
                return false;
            };
            if w <= 0.0 || h <= 0.0 {
                return false;
            }
            node.set_bounds(accesskit::Rect::new(
                (x * self.scale) as f64,
                (y * self.scale) as f64,
                ((x + w) * self.scale) as f64,
                ((y + h) * self.scale) as f64,
            ));
            true
        });
        Some((update.nodes, map, self.mutation_cursor))
    }

    /// This root's scene, cascading only when something actually changed.
    pub fn scene(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
    ) -> netrender::Scene {
        self.ensure(dom, root, sheet, w, h);
        let (lw, lh) = logical_size(self.size, self.scale);
        let view = SubtreeView::new(dom, root);
        let plist = paint_snapshot(
            &view,
            self.snapshot.as_mut().expect("ensure leaves a snapshot"),
            lw,
            lh,
            &self.element_scroll,
            (0.0, 0.0),
        );
        composite(DeviceIntSize::new(lw as i32, lh as i32), &plist)
    }

    /// The same retained forest-root layout, with shared Cambium paint leaves.
    pub fn scene_with_leaves(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
        registry: &mut sprigging::LeafRegistry<u64>,
        cache: &mut sprigging::RenderedLeaves,
    ) -> netrender::Scene {
        self.ensure(dom, root, sheet, w, h);
        let (lw, lh) = logical_size(self.size, self.scale);
        let view = SubtreeView::new(dom, root);
        let snapshot = self.snapshot.as_mut().expect("ensure leaves a snapshot");
        let mut nodes = Vec::new();
        let mut sizes = HashMap::new();
        walk_dom(&view, root, &mut |node| {
            if let (Some(key), Some(fragment)) =
                (custom_leaf_key(&view, node), snapshot.fragments.get(node))
            {
                nodes.push((node, key));
                sizes.insert(
                    key,
                    sprigging::Size {
                        width: fragment.width,
                        height: fragment.height,
                    },
                );
            }
        });
        registry.render_into(|key| sizes.get(&key).copied(), cache);
        let mut plist = paint_snapshot(&view, snapshot, lw, lh, &self.element_scroll, (0., 0.));
        for (node, key) in nodes {
            let Some((x, y, _, _)) =
                snapshot_node_rect(&view, snapshot, node, &self.element_scroll, (0., 0.))
            else {
                continue;
            };
            let Some((vx, vy, vw, vh)) = snapshot_visible_rect(
                &view,
                snapshot,
                node,
                &self.element_scroll,
                (0., 0.),
                (lw, lh),
            ) else {
                continue;
            };
            if let Some(commands) = cache.get(key) {
                let mut clipped = vec![paint_list_api::PaintCmd::PushClip(
                    paint_list_api::ClipSpec {
                        kind: paint_list_api::ClipKind::Rect(paint_list_api::LayoutRect::new(
                            paint_list_api::LayoutPoint::new(vx - x, vy - y),
                            paint_list_api::LayoutPoint::new(vx - x + vw, vy - y + vh),
                        )),
                    },
                )];
                clipped.extend_from_slice(commands);
                clipped.push(paint_list_api::PaintCmd::PopClip);
                plist.push_host_commands_at(paint_list_api::LayoutPoint::new(x, y), &clipped);
            }
        }
        composite(DeviceIntSize::new(lw as i32, lh as i32), &plist)
    }

    /// Scroll a named overflow owner while keeping paint and hit testing aligned.
    pub(crate) fn scroll_element(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
        owner: DomNodeId,
        x: f32,
        y: f32,
        dy: f32,
    ) -> ElementScroll {
        self.ensure(dom, root, sheet, w, h);
        let view = SubtreeView::new(dom, root);
        let snapshot = self.snapshot.as_ref().expect("layout exists");
        let Some((ox, oy, ow, oh)) = snapshot_visible_rect(
            &view,
            snapshot,
            owner,
            &self.element_scroll,
            (0.0, 0.0),
            logical_size(self.size, self.scale),
        ) else {
            return ElementScroll::Outside;
        };
        let (x, y) = (x / self.scale, y / self.scale);
        if x < ox || x >= ox + ow || y < oy || y >= oy + oh {
            return ElementScroll::Outside;
        }
        let Some(owner_fragment) = snapshot.fragments.get(owner) else {
            return ElementScroll::Outside;
        };
        let scoped = cambium_rootstock::WindowDom::new(dom, owner);
        let extent = content_extent(&scoped, &snapshot.fragments);
        let max = (extent.1 - owner_fragment.y - owner_fragment.height).max(0.0);
        let offset = self.element_scroll.entry(owner).or_default();
        let next = if dy.is_finite() {
            (offset.1 - dy / self.scale).clamp(0.0, max)
        } else {
            offset.1
        };
        if next == offset.1 {
            ElementScroll::Boundary
        } else {
            offset.1 = next;
            ElementScroll::Moved
        }
    }

    /// Hit-test this root against the same retained layout the frame painted.
    ///
    /// Sharing the layout with [`scene`](Self::scene) is the point: a hit test
    /// that built its own cascade could disagree with what is on screen, and
    /// it paid the full cost on every pointer press besides.
    pub fn hit_test(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
        x: f32,
        y: f32,
    ) -> Option<DomNodeId> {
        self.ensure(dom, root, sheet, w, h);
        let view = SubtreeView::new(dom, root);
        snapshot_hit_test(
            &view,
            self.snapshot.as_ref().expect("ensure leaves a snapshot"),
            x / self.scale,
            y / self.scale,
            &self.element_scroll,
            (0.0, 0.0),
            logical_size(self.size, self.scale),
        )
    }

    pub(crate) fn app_region_at(
        &mut self,
        dom: &ScriptedDom,
        root: DomNodeId,
        sheet: &str,
        w: u32,
        h: u32,
        x: f32,
        y: f32,
    ) -> cambium_rootstock::AppRegion {
        let Some(node) = self.hit_test(dom, root, sheet, w, h, x, y) else {
            return Default::default();
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return Default::default();
        };
        let value = snapshot
            .styles
            .computed_style(node, "app-region")
            .or_else(|| {
                snapshot
                    .styles
                    .custom_properties(node)?
                    .get("--app-region")
                    .cloned()
            });
        value
            .as_deref()
            .map(cambium_rootstock::AppRegion::parse)
            .unwrap_or_default()
    }
}
