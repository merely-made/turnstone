// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl RetainedLayout {
    /// Per-line paint boxes for an inline element in this document viewport.
    pub(crate) fn inline_box_rects(
        &self,
        dom: &ScriptedDom,
        node: DomNodeId,
    ) -> impl Iterator<Item = NodeRect> + '_ {
        let (rects, (x, y)) = self
            .snapshot
            .as_ref()
            .map_or((&[][..], (0.0, 0.0)), |snapshot| {
                let translated = accumulated_translation(dom, snapshot, node);
                let scroll = ancestor_scroll(dom, node, &self.element_scroll);
                let offset = (
                    translated.0 - scroll.0 - self.viewport_scroll.0,
                    translated.1 - scroll.1 - self.viewport_scroll.1,
                );
                (
                    snapshot
                        .fragments
                        .inline_box_fragments(node)
                        .unwrap_or_default(),
                    offset,
                )
            });
        rects
            .iter()
            .map(move |rect| self.physical((rect.x + x, rect.y + y, rect.width, rect.height)))
    }

    pub fn visible_rect(&self, dom: &ScriptedDom, node: DomNodeId) -> Option<NodeRect> {
        if let Some((layout, owner)) = self.inline_target() {
            if !cambium_rootstock::WindowDom::new(dom, owner).contains(node) {
                return None;
            }
            let layout = layout.borrow();
            let (ox, oy, _, _) = layout.painted_rect(dom, owner)?;
            let (x, y, w, h) = layout.visible_rect(dom, node)?;
            return Some((x - ox, y - oy, w, h));
        }
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        snapshot_visible_rect(
            &scoped,
            self.snapshot.as_ref()?,
            node,
            &self.element_scroll,
            self.viewport_scroll,
            self.logical(),
        )
        .map(|rect| self.physical(rect))
    }

    /// Resolve a painted text point to a byte in this control's descendants.
    /// Keep the retained shaping, transforms, and scroll offsets used by paint.
    pub(crate) fn text_caret_at(
        &mut self,
        dom: &mut ScriptedDom,
        node: DomNodeId,
        x: f32,
        y: f32,
    ) -> Option<cambium::CaretPosition> {
        if let Some((layout, owner)) = self.inline_target() {
            let mut layout = layout.borrow_mut();
            let (ox, oy, _, _) = layout.painted_rect(dom, owner)?;
            return layout.text_caret_at(dom, node, x + ox, y + oy);
        }
        self.snapshot.as_ref()?;
        // Selection and caret projection can replace styled text nodes between
        // moves in one native event batch. Resolve against their current shape.
        let sheet = self.sheet.clone();
        self.ensure(dom, &sheet, self.size.0, self.size.1);
        let (x, y) = (x / self.scale, y / self.scale);
        let snapshot = self.snapshot.as_ref()?;
        let translated = accumulated_translation(dom, snapshot, node);
        let scroll = ancestor_scroll(dom, node, &self.element_scroll);
        let own_scroll = self.element_scroll.get(&node).copied().unwrap_or_default();
        let (text_node, offset) = snapshot.fragments.text_position_at_point(
            x - translated.0 + scroll.0 + own_scroll.0 + self.viewport_scroll.0,
            y - translated.1 + scroll.1 + own_scroll.1 + self.viewport_scroll.1,
        )?;
        let (mut before, mut found) = (0, false);
        walk_dom(dom, node, &mut |descendant| {
            if found {
                return;
            }
            if descendant == text_node {
                found = true;
            } else if let Some(text) = dom.text(descendant) {
                before += text.len();
            }
        });
        found.then_some(cambium::CaretPosition {
            byte: before + offset,
            affinity: cambium::CaretAffinity::Downstream,
        })
    }

    /// Request the nearest viewport movement; the next paint clamps it and
    /// supplies a new visible rectangle. Ancestor clips remain authoritative:
    /// moving the viewport cannot make a hidden nested target clickable.
    pub fn reveal(&self, dom: &ScriptedDom, node: DomNodeId, scroll: &mut PaneScroll) -> bool {
        let Some((x, y, width, height)) = self.painted_rect(dom, node) else {
            return false;
        };
        let nearest = |start: f32, length: f32, extent: f32| {
            if start < 0.0 {
                start
            } else if start + length > extent {
                (start + length - extent).min(start)
            } else {
                0.0
            }
        };
        let viewport = self
            .inline_target()
            .and_then(|(layout, owner)| {
                layout
                    .borrow()
                    .painted_rect(dom, owner)
                    .map(|(_, _, w, h)| (w, h))
            })
            .unwrap_or((self.size.0 as f32, self.size.1 as f32));
        let dx = nearest(x, width, viewport.0);
        let dy = nearest(y, height, viewport.1);
        scroll.nudge(dx, dy);
        true
    }

    /// Bring the retained layout up to date for this frame.
    ///
    /// Each observer reads its own mutation cursor. The shell drains the
    /// shared forest after recording current owner revisions; an observer
    /// behind that drain rebuilds conservatively rather than losing a sibling's
    /// changes. Standalone owners use the same retained path.
    /// Geometry readers use this preparation without emitting a paint list;
    /// `scene_resources` owns explicit scene production.
    pub(crate) fn ensure(&mut self, dom: &mut ScriptedDom, sheet: &str, w: u32, h: u32) {
        // Every window and body observes the same forest. Reading a sibling
        // cannot consume mutations that another window still needs to see.
        let (base, pending) = dom.pending_mutations();
        let end = base + pending.len() as u64;
        let missed = self.mutation_cursor < base;
        let start = self
            .mutation_cursor
            .saturating_sub(base)
            .min(pending.len() as u64) as usize;
        let mutations = &pending[start..];
        let structural = mutations
            .iter()
            .any(|m| !matches!(m, layout_dom_api::DomMutation::AttributeChanged { .. }))
            || missed;
        let resized = self.size != (w, h) || self.laid_at != self.scale;
        let resheeted = self.sheet != sheet;
        if self.snapshot.is_some() && mutations.is_empty() && !missed && !resized && !resheeted {
            return;
        }
        let full_rebuild = self.snapshot.is_none() || structural || resized || resheeted;
        tracing::debug!(
            structural,
            mutations = mutations.len(),
            resized,
            resheeted,
            full_rebuild,
            "pane Livery layout refreshed"
        );
        if full_rebuild {
            self.rebuilds = self.rebuilds.saturating_add(1);
        }
        let text = self
            .snapshot
            .take()
            .map_or_else(TextSystem::new, |snapshot| snapshot.text);
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        let (lw, lh) = logical_size((w, h), self.scale);
        self.replace_snapshot(Some(build_livery_snapshot(&scoped, sheet, lw, lh, text)));
        self.mutation_cursor = end;
        self.size = (w, h);
        self.laid_at = self.scale;
        self.sheet = sheet.to_string();
        let extent = self
            .snapshot
            .as_ref()
            .expect("a refreshed snapshot is live")
            .content_extent;
        self.viewport_scroll = clamp_scroll(self.viewport_scroll, extent, (lw, lh));
        if self.root.is_none() {
            let mut observed = Vec::new();
            dom.drain_mutations(&mut observed);
        }
    }

    /// [`scene_from_dom`] against the retained layout.
    pub fn scene(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        w: u32,
        h: u32,
    ) -> netrender::Scene {
        match self.scene_resources(dom, sheet, w, h) {
            Ok(translated) => translated.scene,
            Err(error) => {
                let (lw, lh) = logical_size((w, h), self.scale);
                pane_scene(&format!("Surface cannot render: {error}"), lw, lh)
            },
        }
    }

    /// Keep the GPU mask requests together with the exact emitted scene.
    /// The rendering owner builds these resources before rasterization.
    pub(crate) fn scene_resources(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        w: u32,
        h: u32,
    ) -> Result<paint_list_render::TranslatedDisplayList, paint_list_render::TranslationError> {
        self.ensure(dom, sheet, w, h);
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        let mut live_keys = std::collections::HashSet::new();
        walk_dom(&scoped, scoped.document(), &mut |node| {
            if let Some(key) = custom_leaf_key(&scoped, node) {
                live_keys.insert(key);
            }
        });
        self.inline_leaves.retain(|key, _| live_keys.contains(key));
        let (lw, lh) = self.logical();
        let mut plist = paint_snapshot(
            &scoped,
            self.snapshot.as_mut().expect("ensure leaves a snapshot"),
            lw,
            lh,
            &self.element_scroll,
            self.viewport_scroll,
        );
        plist.splice_host_leaf_slots(|key| self.inline_leaves.get(&key).cloned(), |_| None);
        self.splice_text_paint(&scoped, &mut plist);
        composite_resources(DeviceIntSize::new(lw as i32, lh as i32), &plist)
    }

    fn splice_text_paint(
        &self,
        dom: &cambium_rootstock::WindowDom<'_>,
        list: &mut LiveryPaintList,
    ) {
        use genet_livery::TextPaintPhase;
        use paint_list_api::{
            BorderDetails, BorderItem, BorderSide, BorderStyle, ColorF, CommonPlacement,
            LayoutPoint, LayoutRect, LayoutSideOffsets, LayoutSize, NormalBorder,
        };

        let highlight = self.focus_highlight.and_then(|node| {
            let fragment = self.snapshot.as_ref()?.fragments.get(node)?;
            let bounds = LayoutRect::from_origin_and_size(
                LayoutPoint::new(fragment.x, fragment.y),
                LayoutSize::new(fragment.width, fragment.height),
            );
            let side = BorderSide {
                color: ColorF::new(0.67, 0.80, 1.0, 1.0),
                style: BorderStyle::Solid,
            };
            let border = PaintCmd::DrawBorder(BorderItem {
                placement: CommonPlacement::new(bounds),
                widths: LayoutSideOffsets::new(2.0, 2.0, 2.0, 2.0),
                details: BorderDetails::Normal(NormalBorder {
                    left: side,
                    right: side,
                    top: side,
                    bottom: side,
                    ..NormalBorder::default()
                }),
            });
            Some((dom.opaque_id(node), border))
        });
        if highlight.is_none() && self.native_sources.is_empty() {
            return;
        }
        // The node's paint slot already carries its scroll, clipping and stacking.
        list.splice_text_paint_slots(|node, phase| match phase {
            TextPaintPhase::BeforeContent => highlight
                .as_ref()
                .filter(|(target, _)| *target == node)
                .map(|(_, border)| vec![border.clone()]),
            TextPaintPhase::AfterContent => self.native_sources.get(&node).cloned(),
        });
    }

    /// Native producer pixels are staged separately under stable image keys.
    /// A new content generation updates the resource metadata without changing
    /// the translated paint. Layout, placement, or leaf paint changes rebuild it.
    pub(crate) fn native_scene_resources(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        w: u32,
        h: u32,
    ) -> Result<(paint_list_render::TranslatedDisplayList, bool), paint_list_render::TranslationError>
    {
        if std::env::var_os("TURNSTONE_PROFILE_BYPASS_NATIVE_PAINT").is_some() {
            self.native_paint = None;
            return self
                .scene_resources(dom, sheet, w, h)
                .map(|scene| (scene, false));
        }
        self.ensure(dom, sheet, w, h);
        if let Some(memo) = self.native_paint.as_ref()
            && memo.viewport_scroll == self.viewport_scroll
            && memo.element_scroll == self.element_scroll
            && memo.inline_leaves == self.inline_leaves
        {
            let mut external_textures = memo.translated.external_textures.clone();
            for draw in &mut external_textures {
                for command in self.native_sources.values().flatten() {
                    if let PaintCmd::DrawExternalTexture(source) = command
                        && source.texture_key == draw.texture_key
                    {
                        draw.content_generation = source.content_generation;
                        break;
                    }
                }
            }
            return Ok((
                paint_list_render::TranslatedDisplayList {
                    scene: memo.translated.scene.clone(),
                    external_textures,
                    box_shadow_masks: memo.translated.box_shadow_masks.clone(),
                },
                true,
            ));
        }
        let translated = self.scene_resources(dom, sheet, w, h)?;
        self.native_paint = Some(NativePaintMemo {
            identity: std::rc::Rc::new(()),
            viewport_scroll: self.viewport_scroll,
            element_scroll: self.element_scroll.clone(),
            inline_leaves: self.inline_leaves.clone(),
            translated: paint_list_render::TranslatedDisplayList {
                scene: translated.scene.clone(),
                external_textures: translated.external_textures.clone(),
                box_shadow_masks: translated.box_shadow_masks.clone(),
            },
        });
        Ok((translated, false))
    }

    pub(crate) fn native_paint_identity(&self) -> Option<std::rc::Rc<()>> {
        self.native_paint.as_ref().map(|memo| memo.identity.clone())
    }

    /// [`scene_from_dom_scrolled`] against the retained layout.
    pub fn scene_scrolled(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        w: u32,
        h: u32,
        scroll: &mut PaneScroll,
    ) -> netrender::Scene {
        self.scene_scrolled_with_leaves(dom, sheet, (w, h), scroll, None)
    }

    pub(crate) fn scene_scrolled_with_leaves(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        (w, h): (u32, u32),
        scroll: &mut PaneScroll,
        leaves: Option<(
            &mut sprigging::LeafRegistry<u64>,
            &mut sprigging::RenderedLeaves,
        )>,
    ) -> netrender::Scene {
        if let Some((layout, owner)) = self.inline_target() {
            let mut layout = layout.borrow_mut();
            let scale = layout.scale;
            let root = self.inline_scroll_root.unwrap_or(owner);
            // The pane's scroll is physical; the frame's fragments are in
            // layout pixels.
            let mut offset = (scroll.offset.0 / scale, scroll.offset.1 / scale);
            if let Some(snapshot) = &layout.snapshot {
                if let Some(fragment) = snapshot.fragments.get(owner) {
                    let scoped = cambium_rootstock::WindowDom::new(dom, owner);
                    let extent = content_extent(&scoped, &snapshot.fragments);
                    let viewport = (
                        fragment.width.round().max(1.0) as u32,
                        fragment.height.round().max(1.0) as u32,
                    );
                    let extent = (extent.0 - fragment.x, extent.1 - fragment.y);
                    offset = clamp_scroll(offset, extent, viewport);
                    scroll.offset = (offset.0 * scale, offset.1 * scale);
                    if let Some(bar) = self.inline_bar {
                        let mut commands = LiveryPaintList::new(
                            DeviceIntSize::new(viewport.0 as i32, viewport.1 as i32),
                            0,
                        );
                        append_scrollbars(&mut commands, extent, viewport, offset, scroll.alpha());
                        layout
                            .inline_leaves
                            .insert(dom.opaque_id(bar), commands.commands().to_vec());
                    }
                }
            }
            layout.element_scroll.insert(root, offset);
            return netrender::Scene::default();
        }

        self.ensure(dom, sheet, w, h);
        let (lw, lh) = self.logical();
        let scale = self.scale;
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        let snapshot = self.snapshot.as_mut().expect("ensure leaves a snapshot");
        self.viewport_scroll = clamp_scroll(
            (scroll.offset.0 / scale, scroll.offset.1 / scale),
            snapshot.content_extent,
            (lw, lh),
        );
        scroll.offset = (
            self.viewport_scroll.0 * scale,
            self.viewport_scroll.1 * scale,
        );
        let viewport = DeviceIntSize::new(lw as i32, lh as i32);
        let mut plist = paint_snapshot(
            &scoped,
            snapshot,
            lw,
            lh,
            &self.element_scroll,
            self.viewport_scroll,
        );
        if let Some((registry, cache)) = leaves {
            let mut sizes = HashMap::new();
            walk_dom(&scoped, scoped.document(), &mut |node| {
                if let (Some(key), Some(fragment)) =
                    (custom_leaf_key(&scoped, node), snapshot.fragments.get(node))
                {
                    sizes.insert(
                        key,
                        sprigging::Size {
                            width: fragment.width,
                            height: fragment.height,
                        },
                    );
                }
            });
            cache.retain_keys(|key| sizes.contains_key(&key));
            registry.render_into(|key| sizes.get(&key).copied(), cache);
            plist.splice_host_leaf_slots(|key| cache.get(key).map(<[_]>::to_vec), |_| None);
        }
        append_scrollbars(
            &mut plist,
            snapshot.content_extent,
            (lw, lh),
            self.viewport_scroll,
            scroll.alpha(),
        );
        self.splice_text_paint(&scoped, &mut plist);
        composite(viewport, &plist)
    }

    /// [`scene_from_dom_with_leaves`] against the retained layout.
    pub fn scene_with_leaves(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        w: u32,
        h: u32,
        registry: &mut sprigging::LeafRegistry<u64>,
        cache: &mut sprigging::RenderedLeaves,
    ) -> netrender::Scene {
        if let Some((layout, owner)) = self.inline_target() {
            let mut layout = layout.borrow_mut();
            let sheet = layout.sheet.clone();
            let (width, height) = layout.size;
            layout.ensure(dom, &sheet, width, height);
            let scoped = cambium_rootstock::WindowDom::new(dom, owner);
            let mut sizes = HashMap::new();
            walk_dom(&scoped, owner, &mut |node| {
                if let (Some(key), Some(fragment)) = (
                    custom_leaf_key(&scoped, node),
                    layout.snapshot.as_ref().and_then(|s| s.fragments.get(node)),
                ) {
                    sizes.insert(key, (fragment.width, fragment.height));
                }
            });
            registry.render_into(
                |key| {
                    sizes
                        .get(&key)
                        .map(|&(width, height)| sprigging::Size { width, height })
                },
                cache,
            );
            for key in sizes.keys() {
                if let Some(commands) = cache.get(*key) {
                    layout.inline_leaves.insert(*key, commands.to_vec());
                }
            }
            return netrender::Scene::default();
        }
        self.ensure(dom, sheet, w, h);
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        let snapshot = self.snapshot.as_mut().expect("ensure leaves a snapshot");
        let mut sizes = HashMap::new();
        walk_dom(&scoped, scoped.document(), &mut |node| {
            if let (Some(key), Some(fragment)) =
                (custom_leaf_key(&*dom, node), snapshot.fragments.get(node))
            {
                sizes.insert(key, (fragment.width, fragment.height));
            }
        });
        registry.render_into(
            |key| {
                sizes.get(&key).map(|&(w, h)| sprigging::Size {
                    width: w,
                    height: h,
                })
            },
            cache,
        );
        let (lw, lh) = logical_size(self.size, self.scale);
        let viewport = DeviceIntSize::new(lw as i32, lh as i32);
        let mut plist = paint_snapshot(
            &scoped,
            snapshot,
            lw,
            lh,
            &self.element_scroll,
            self.viewport_scroll,
        );
        walk_dom(&scoped, scoped.document(), &mut |node| {
            let Some(key) = custom_leaf_key(&*dom, node) else {
                return;
            };
            let Some((x, y, _, _)) = snapshot_node_rect(
                &scoped,
                snapshot,
                node,
                &self.element_scroll,
                self.viewport_scroll,
            ) else {
                return;
            };
            if let Some(commands) = cache.get(key) {
                plist.push_host_commands_at(paint_list_api::LayoutPoint::new(x, y), commands);
            }
        });
        composite(viewport, &plist)
    }

    /// Hit-test against the layout the last frame painted.
    ///
    /// Sharing the retained layout with paint is the point, not only a saving:
    /// a click must resolve against the fragments on screen, and a
    /// freshly-built layout matches them only by coincidence.
    pub fn hit_test(
        &mut self,
        dom: &mut ScriptedDom,
        sheet: &str,
        w: u32,
        h: u32,
        x: f32,
        y: f32,
    ) -> Option<DomNodeId> {
        if self.inline_target().is_some() {
            return self.inline_hit(dom, x, y);
        }

        self.ensure(dom, sheet, w, h);
        let scoped =
            cambium_rootstock::WindowDom::new(dom, self.root.unwrap_or_else(|| dom.document()));
        snapshot_hit_test(
            &scoped,
            self.snapshot.as_ref().expect("ensure leaves a snapshot"),
            x / self.scale,
            y / self.scale,
            &self.element_scroll,
            self.viewport_scroll,
            self.logical(),
        )
    }
}
