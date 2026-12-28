use super::*;

const NODE_TEXTURE_KEYS: u64 = 0x0e4f_4445_0000_0000;
const _: () = assert!((NODE_TEXTURE_KEYS | 0xffff_ffff) < 1 << 62);

pub(crate) fn node_texture_key(pane: PaneId) -> u64 {
    NODE_TEXTURE_KEYS | (pane.0 as u64 & 0xffff_ffff)
}

impl App {
    pub fn graph_pane_frame(
        &mut self,
        pane: PaneId,
        width: u32,
        height: u32,
    ) -> Option<(netrender::Scene, bool)> {
        let scale = self.pane_layout_scale(pane);
        let (width, height) = (
            (width as f32 / scale).round().max(1.0) as u32,
            (height as f32 / scale).round().max(1.0) as u32,
        );
        let theme = self.map_theme();
        let graph = self.graph_for_pane(pane)?;
        let page = self.current_page(graph);
        let mut transition = self.graph_runtimes.get_mut(graph)?.scene_transition.take();
        let restored =
            std::mem::take(&mut self.graph_runtimes.get_mut(graph)?.scene_restore_pending);
        let fit = width > 1 && height > 1 && self.graph_views.take_fit(pane);
        static CLOCK: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let host_ms = CLOCK
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0;
        #[cfg(feature = "canvas-gpu-nodes")]
        let node_tier = self.graph_runtimes.node_device().is_some()
            && self.shell_chrome_config().appearance.gpu_map
            && self.space_of(pane) == Some(SpaceRef::Primary);
        let adaptive = self.graph_views.detail(pane)
            .unwrap_or(self.shell_chrome_config().appearance.adaptive_map_detail);
        let mut parts = self.graph_views.parts.take(pane);
        let focus = self.graph_pane_focused_member(pane);
        let result = self.with_graph_pane(pane, |canvas| {
            canvas.set_gpu_node_target(node_texture_key(pane), scale);
            canvas.set_adaptive_detail(adaptive);
            #[cfg(feature = "canvas-gpu-nodes")]
            canvas.set_gpu_node_tier(node_tier);
            if let Some(theme) = &theme {
                canvas.apply_theme(theme);
            }
            if (!restored || !canvas.prime_restored_layout(width, height))
                && canvas.drive_layout_strategy(width, height)
            {
                transition = None;
                canvas.take_stop_return();
            }
            let id = canvas.layout_strategy().unwrap_or("free").to_owned();
            cartography::canvas::physics_controls::advance_arrangement(
                canvas,
                &mut transition,
                &id,
                host_ms,
            );
            if fit {
                canvas.fit_visible_on_next_frame();
            }
            let (mut scene, redraw) = if tracing::enabled!(
                target: "turnstone::shell::render",
                tracing::Level::DEBUG
            ) {
                let (scene, redraw, profile) = canvas.frame_profiled(width, height, || {
                    CLOCK
                        .get_or_init(std::time::Instant::now)
                        .elapsed()
                        .as_secs_f64()
                        * 1000.0
                });
                let [
                    physics,
                    prepare,
                    underlay,
                    dom_prepare,
                    dom_mutate,
                    dom_frame,
                    faces,
                    overlays,
                    cull,
                    lower,
                ] = profile.stage_ms;
                #[cfg(feature = "canvas-gpu")]
                let (submissions, answers) = canvas
                    .physics_device()
                    .map_or((0, 0), |device| (device.submissions(), device.answers()));
                #[cfg(not(feature = "canvas-gpu"))]
                let (submissions, answers) = (0u64, 0u64);
                tracing::debug!(
                    target: "turnstone::shell::render",
                    nodes = profile.total_nodes,
                    visible = profile.visible_nodes,
                    cmds_before_cull = profile.paint_commands_before_cull,
                    cmds_after_cull = profile.paint_commands_after_cull,
                    physics, prepare, underlay, dom_prepare, dom_mutate, dom_frame, faces,
                    overlays, cull, lower, submissions, answers,
                    "graph canvas frame"
                );
                (scene, redraw)
            } else {
                canvas.frame(width, height)
            };
            if let Some(document) = page {
                crate::current_page::paint(
                    canvas,
                    document,
                    (width, height),
                    |x, y, angle, w, h, color| {
                        let transform = netrender::Transform::rotate_2d(angle)
                            .then(&netrender::Transform::translate_2d(x, y));
                        let id = scene.push_transform(transform);
                        scene.push_rect_transformed(-w, -h, w, h, color, id);
                    },
                );
            }
            parts.draw(canvas, focus, &mut scene, width, height);
            (
                scene,
                redraw || transition.is_some() || canvas.has_stop_return(),
            )
        });
        self.graph_views.parts.put(pane, parts);
        self.graph_runtimes.get_mut(graph)?.scene_transition = transition;
        result
    }

    #[cfg(feature = "canvas-gpu-nodes")]
    pub fn graph_pane_node_target(
        &self,
        pane: PaneId,
    ) -> Option<cartography::canvas::GpuNodeTarget> {
        let graph = self.graph_for_pane(pane)?;
        self.graph_runtimes.canvas(graph)?.gpu_node_target()
    }

    pub fn graph_pane_focused_member(&self, pane: PaneId) -> Option<uuid::Uuid> {
        self.graph_views.focused_member(pane).or_else(|| {
            self.graph_for_pane(pane)
                .and_then(|graph| self.graph_runtimes.canvas(graph))
                .and_then(cartography::canvas::Canvas::focused_member)
        })
    }

    pub fn focused_graph_pane(&self) -> Option<PaneId> {
        match self.focus {
            FocusTarget::Graph(pane) => Some(pane),
            FocusTarget::Chrome | FocusTarget::Content { .. } | FocusTarget::Pane(_) => None,
        }
    }

    pub fn workbench_owner_pane(&self) -> Option<PaneId> {
        self.active_pane
            .filter(|pane| self.pane_content(*pane) == Some(&PaneContent::Workbench))
            .or_else(|| self.focused_graph_pane())
    }

    pub fn graph_pane_node_at_screen(
        &mut self,
        pane: PaneId,
        x: f32,
        y: f32,
    ) -> Option<uuid::Uuid> {
        let (x, y) = self.logical(pane, x, y);
        self.with_graph_pane(pane, |canvas| canvas.node_at_screen(x, y))
            .flatten()
    }

    pub fn graph_pane_select_member(&mut self, pane: PaneId, member: uuid::Uuid) -> bool {
        self.with_graph_pane(pane, |canvas| canvas.select_member(member))
            .unwrap_or(false)
    }

    pub fn graph_pane_cursor_moved(&mut self, pane: PaneId, x: f32, y: f32) -> bool {
        let (x, y) = self.logical(pane, x, y);
        if self.graph_views.parts.moved(pane, x, y) {
            return true;
        }
        self.reading
            .scope
            .activation
            .entry(pane)
            .or_default()
            .moved((x, y));
        self.with_graph_pane(pane, |canvas| canvas.cursor_moved(x, y))
            .unwrap_or(false)
    }

    pub fn graph_pane_wheel(&mut self, pane: PaneId, dx: f32, dy: f32) -> bool {
        let (dx, dy) = self.logical(pane, dx, dy);
        if self.graph_views.parts.scroll_selection(pane, dy) {
            return true;
        }
        self.with_graph_pane(pane, |canvas| canvas.wheel(dx, dy))
            .unwrap_or(false)
    }

    pub fn graph_pane_pointer_down(
        &mut self,
        pane: PaneId,
        button: cartography::canvas::PointerButton,
        x: f32,
        y: f32,
    ) -> bool {
        let (x, y) = self.logical(pane, x, y);
        if button == cartography::canvas::PointerButton::Left
            && self.graph_views.parts.press(pane, x, y)
            || self.graph_views.parts.reading_selection(pane)
        {
            self.reading
                .scope
                .activation
                .entry(pane)
                .or_default()
                .cancel();
            return true;
        }
        let member = self
            .with_graph_pane(pane, |canvas| canvas.node_at_screen(x, y))
            .flatten()
            .and_then(|member| {
                self.graph_for_pane(pane)
                    .and_then(|graph| self.graph_runtimes.get(graph))
                    .map(|runtime| (runtime.instance, member))
            });
        self.reading
            .scope
            .activation
            .entry(pane)
            .or_default()
            .press(
                member,
                (x, y),
                button != cartography::canvas::PointerButton::Left,
            );
        if let Some(graph) = self.graph_for_pane(pane) {
            self.graph_runtimes.get_mut(graph).unwrap().scene_transition = None;
        }
        self.with_graph_pane(pane, |canvas| {
            canvas.take_stop_return();
            canvas.pointer_down(button, x, y)
        })
        .unwrap_or(false)
    }

    pub fn graph_pane_take_context_request(
        &mut self,
        pane: PaneId,
    ) -> Option<cartography::canvas::ContextRequest> {
        self.with_graph_pane(pane, |canvas| canvas.take_context_request())
            .flatten()
    }

    pub fn graph_pane_pointer_up(
        &mut self,
        pane: PaneId,
        button: cartography::canvas::PointerButton,
        x: f32,
        y: f32,
    ) -> bool {
        let (x, y) = self.logical(pane, x, y);
        if button == cartography::canvas::PointerButton::Left
            && self.graph_views.parts.release(pane, x, y)
            || self.graph_views.parts.reading_selection(pane)
        {
            return true;
        }
        let handled = self
            .with_graph_pane(pane, |canvas| canvas.pointer_up(button, x, y))
            .unwrap_or(false);
        let member = self
            .with_graph_pane(pane, |canvas| canvas.node_at_screen(x, y))
            .flatten()
            .and_then(|member| {
                self.graph_for_pane(pane)
                    .and_then(|graph| self.graph_runtimes.get(graph))
                    .map(|runtime| (runtime.instance, member))
            });
        static CLOCK: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let now = CLOCK
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0;
        if button == cartography::canvas::PointerButton::Left {
            if let Some(member) = self
                .reading
                .scope
                .activation
                .entry(pane)
                .or_default()
                .release(member, (x, y), now)
            {
                self.reading.scope.read_request = self
                    .graph_for_pane(pane)
                    .map(|graph| (graph, member.0, member.1));
            }
        } else {
            self.reading
                .scope
                .activation
                .entry(pane)
                .or_default()
                .cancel();
        }
        handled
    }

    pub fn note_place_refusal(&mut self, reason: String) {
        self.events.push(AppEvent::PlaceRefused(reason));
    }

    pub(crate) fn note_retained_clip_refusal(&mut self, reason: String) {
        self.events.push(AppEvent::AffordanceUnavailable {
            what: "retained-clip",
            target: reason,
        });
    }

    pub(crate) fn note_clip_package_exported(
        &mut self,
        clip: eidetic::ManifestId,
        path: &std::path::Path,
    ) {
        self.events.push(AppEvent::ClipPackageExported {
            clip: crate::retained_clip::address(clip),
            path: path.display().to_string(),
        });
    }

    #[cfg(feature = "authoring")]
    pub(crate) fn note_signed_clip_shared(&mut self, link: String, file: &std::path::Path) {
        self.events.push(AppEvent::ClipPackageExported {
            clip: link,
            path: file.display().to_string(),
        });
    }

    pub fn knot_documents(&self) -> &[crate::observe::KnotDocumentFacts] {
        &self.knot_documents
    }

    pub fn set_knot_documents(&mut self, facts: Vec<crate::observe::KnotDocumentFacts>) {
        self.knot_documents = facts;
    }

    pub fn take_events(&mut self) -> Vec<AppEvent> {
        self.events_base += self.events.len() as u64;
        self.events_seen = 0;
        std::mem::take(&mut self.events)
    }

    pub fn physics_refusal(&self) -> Option<&cartography::canvas::OverlayRefusal> {
        self.physics_refusal.as_ref().and_then(|(graph, refusal)| {
            (*graph == self.graph_runtimes.active_graph()).then_some(refusal)
        })
    }

    pub(super) fn record_physics_result(
        &mut self,
        result: Result<(), cartography::canvas::OverlayRefusal>,
    ) {
        self.physics_refusal = match result {
            Ok(()) => None,
            Err(refusal) => {
                self.events.push(AppEvent::PhysicsRefused(refusal.clone()));
                Some((self.graph_runtimes.active_graph(), refusal))
            },
        };
    }

    pub(crate) fn unseen_events(&self) -> &[AppEvent] {
        let seen = self.events_seen.min(self.events.len());
        &self.events[seen..]
    }

    pub(crate) fn mark_events_seen(&mut self) {
        self.events_seen = self.events.len();
    }

    pub(crate) fn events_len(&self) -> usize {
        self.events.len()
    }

    pub(crate) fn events_base(&self) -> u64 {
        self.events_base
    }

    pub(super) fn seed_lens_space(&mut self) -> usize {
        let pane_id = PaneId(self.next_pane_id);
        self.next_pane_id += 1;
        let ordinal = self.lenses.len();
        self.lenses.push(Some(FrisketLayout {
            id: crate::panes::FrisketId::new(format!("lens-{ordinal}")),
            label: format!("lens {ordinal}"),
            root: PaneNode::Leaf {
                pane_id,
                content: PaneContent::Orrery,
                graph_id: self.graph_runtimes.active_graph(),
            },
        }));
        self.lens_blueprints.push(None);
        ordinal
    }

    pub(crate) fn blueprint_space(&self, space: SpaceRef) -> Option<&SpaceBlueprint> {
        match space {
            SpaceRef::Primary => self.primary_blueprint.as_ref(),
            SpaceRef::Lens(ordinal) => self.lens_blueprints.get(ordinal).and_then(Option::as_ref),
        }
    }

    pub(super) fn take_blueprint_space(&mut self, space: SpaceRef) -> Option<SpaceBlueprint> {
        match space {
            SpaceRef::Primary => self.primary_blueprint.take(),
            SpaceRef::Lens(ordinal) => self.lens_blueprints.get_mut(ordinal).and_then(Option::take),
        }
    }

    pub(crate) fn raise_floating_pane(&mut self, pane: PaneId) -> bool {
        let Some(space) = self.space_of(pane) else {
            return false;
        };
        if self.ensure_shared_space(space).is_err() {
            return false;
        }
        self.space_mut(space)
            .and_then(|layout| layout.workspace_mut())
            .is_some_and(|frame| {
                frame
                    .apply(&workbench::FloatEvent::Raise(workbench::TileId(pane.0)).into())
                    .is_ok_and(|outcome| outcome.changed())
            })
    }

    pub(super) fn target_lens(&mut self, exclude: Option<SpaceRef>) -> (usize, Vec<Effect>) {
        let mut effects = Vec::new();
        let target = self
            .lenses
            .iter()
            .enumerate()
            .rev()
            .find(|(i, s)| s.is_some() && exclude != Some(SpaceRef::Lens(*i)))
            .map(|(i, _)| i);
        let ordinal = match target {
            Some(ordinal) => ordinal,
            None => {
                let ordinal = self.seed_lens_space();
                self.events.push(AppEvent::WindowOpened);
                effects.push(Effect::OpenWindow { ordinal });
                ordinal
            },
        };
        (ordinal, effects)
    }

    pub(super) fn land_leaf_at_lens(&mut self, leaf: PaneNode, ordinal: usize) {
        if let Some(Some(lens)) = self.lenses.get_mut(ordinal) {
            let anchor_path = lens
                .iter_leaves()
                .last()
                .map(|(id, _, _)| id)
                .and_then(|id| crate::pane::path_of(lens, id))
                .unwrap_or_default();
            lens.summon_leaf(&anchor_path, InsertSide::Right, leaf);
        }
    }

    pub(super) fn land_leaf_in_lens(
        &mut self,
        leaf: PaneNode,
        exclude: Option<SpaceRef>,
    ) -> Vec<Effect> {
        let (ordinal, effects) = self.target_lens(exclude);
        self.land_leaf_at_lens(leaf, ordinal);
        effects
    }

    pub fn space_of(&self, pane: PaneId) -> Option<SpaceRef> {
        if self.frisket.iter_leaves().any(|(id, _, _)| id == pane) {
            return Some(SpaceRef::Primary);
        }
        self.lenses.iter().enumerate().find_map(|(i, s)| {
            s.as_ref()
                .filter(|space| space.iter_leaves().any(|(id, _, _)| id == pane))
                .map(|_| SpaceRef::Lens(i))
        })
    }

    pub(crate) fn panes_of_kind(&self, kind: &crate::panes::PaneKindId) -> Vec<PaneId> {
        std::iter::once(&self.frisket)
            .chain(self.lenses.iter().flatten())
            .flat_map(|space| space.iter_leaves())
            .filter(|(_, content, _)| &content.kind_id() == kind)
            .map(|(pane, _, _)| pane)
            .collect()
    }

    pub fn space(&self, space: SpaceRef) -> Option<&FrisketLayout> {
        match space {
            SpaceRef::Primary => Some(&self.frisket),
            SpaceRef::Lens(i) => self.lenses.get(i).and_then(Option::as_ref),
        }
    }

    pub(crate) fn space_mut(&mut self, space: SpaceRef) -> Option<&mut FrisketLayout> {
        match space {
            SpaceRef::Primary => Some(&mut self.frisket),
            SpaceRef::Lens(i) => self.lenses.get_mut(i).and_then(Option::as_mut),
        }
    }

    pub fn note(&mut self, event: AppEvent) {
        self.events.push(event);
    }
}
