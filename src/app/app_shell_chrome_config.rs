use super::*;

impl App {
    pub fn shell_chrome_config(&self) -> &ShellChromeConfig {
        self.shell.chrome()
    }

    pub(crate) fn map_navigation_active(&self) -> bool {
        let has_reader = self
            .frisket
            .iter_leaves()
            .any(|(_, content, _)| matches!(content, PaneContent::Workbench));
        if !has_reader {
            return false;
        }
        let visible = self
            .frisket
            .outer_workspace()
            .ok()
            .map(|frame| frame.active_ids())
            .unwrap_or_default();
        let reader_visible = visible
            .iter()
            .any(|id| self.pane_content(PaneId(id.0)) == Some(&PaneContent::Workbench));
        !reader_visible
            || self
                .active_pane
                .is_some_and(|pane| self.pane_content(pane) == Some(&PaneContent::Orrery))
    }

    pub fn set_shell_chrome_config(&mut self, chrome: ShellChromeConfig) {
        self.shell.set_chrome(chrome);
    }

    pub(crate) fn apply_chrome_settings_snapshot(
        &mut self,
        settings: &crate::settings_pane::ChromeSettings,
    ) -> bool {
        self.cascade_budget = settings.cascade_budget();
        let engine_changed = self.engine_enablement != settings.engine_enablement;
        if engine_changed {
            self.engine_enablement = settings.engine_enablement.clone();
        }
        self.filter_lists = settings.filter_lists().clone();

        let mut chrome = self.shell_chrome_config().clone();
        settings.apply_to(&mut chrome);
        if chrome == *self.shell_chrome_config() {
            engine_changed
        } else {
            self.set_shell_chrome_config(chrome);
            true
        }
    }

    pub fn shell_transcript(&self) -> &crate::shell_services::ShellTranscript {
        self.shell.transcript()
    }

    pub fn take_requested_shell_context(&mut self) -> Option<ContextSnapshot> {
        self.shell.take_requested_context()
    }

    pub(crate) fn fallback_shell_context(&self) -> ContextSnapshot {
        ContextSnapshot {
            pane: self.active_pane,
            context: crate::panes::PaneContext {
                session: Some(self.session_id),
                ..crate::panes::PaneContext::default()
            },
        }
    }

    pub fn container_id(&self) -> Option<uuid::Uuid> {
        self.sessions
            .get(self.session_id)
            .map(|m| *m.root_graph_id.as_uuid())
    }

    pub fn drive_layout_strategy(&mut self, w: u32, h: u32) {
        let graph = self.graph_runtimes.active_graph();
        let runtime = self
            .graph_runtimes
            .get_mut(graph)
            .expect("active graph runtime");
        let restored = std::mem::take(&mut runtime.scene_restore_pending);
        if !restored || !runtime.canvas.prime_restored_layout(w, h) {
            runtime.canvas.drive_layout_strategy(w, h);
        }
    }

    pub fn refresh_facets(&mut self) {
        self.stage_active_facets();
    }

    fn stage_active_facets(&mut self) -> Option<crate::scene_state::StagedScene> {
        let graph = self.graph_runtimes.active_graph();
        let container = self.container_id().unwrap_or(*graph.as_uuid());
        let runtime = self.graph_runtimes.get_mut(graph)?;
        let written = runtime.settled.as_ref().map(super::Settled::web_states);
        if let Err(error) = crate::graph_facets::edit_canvas_facets(&mut runtime.canvas, |facets| {
            crate::session::web_facets::write_web_states_since(facets, &self.browser, written)
        }) {
            tracing::warn!(%error, "could not project browser state facets");
        }
        let previous = runtime.settled.as_ref().and_then(|held| {
            Some((held.scene.as_ref()?, held.graph().facets()))
        });
        crate::scene_state::stage_scene_since(&mut runtime.canvas, container, &runtime.view, previous)
    }

    pub(crate) fn settle_graph(
        &mut self,
    ) -> Result<std::sync::Arc<kernel::graph::Graph>, periplus::FacetError> {
        let scene = self.stage_active_facets();
        let graph = self.graph_runtimes.active_graph();
        let runtime = self
            .graph_runtimes
            .get_mut(graph)
            .expect("active graph runtime");
        let checked = runtime.settled.as_ref().map(|settled| &**settled.graph());
        crate::content_classes::reconcile_since(&mut runtime.canvas, checked)?;
        let graph = std::sync::Arc::new(runtime.canvas.graph().clone());
        let mut settled = super::Settled::new(graph.clone(), self.browser.clone());
        settled.scene = scene;
        runtime.settled = Some(settled);
        Ok(graph)
    }

    pub fn pane_content(&self, pane: PaneId) -> Option<&PaneContent> {
        self.frisket
            .iter_leaves()
            .chain(self.lenses.iter().flatten().flat_map(|s| s.iter_leaves()))
            .find(|(id, _, _)| *id == pane)
            .map(|(_, content, _)| content)
    }

    pub fn graph_for_pane(&self, pane: PaneId) -> Option<GraphId> {
        self.frisket
            .iter_leaves()
            .chain(
                self.lenses
                    .iter()
                    .flatten()
                    .flat_map(|space| space.iter_leaves()),
            )
            .find(|(id, _, _)| *id == pane)
            .map(|(_, _, graph)| graph)
            .filter(|graph| *graph != GraphId::nil())
    }

    pub fn default_graph_pane(&self) -> PaneId {
        self.frisket
            .iter_leaves()
            .find(|(_, content, _)| matches!(content, PaneContent::Orrery))
            .map(|(id, _, _)| id)
            .unwrap_or(PaneId(0))
    }

    pub fn forme_for_pane(&self, pane: PaneId) -> Option<FormeRuntimeKey> {
        let graph = self.graph_for_pane(pane)?;
        self.pane_content(pane)
            .filter(|content| content.follows_active_graph())?;
        Some(FormeRuntimeKey {
            graph,
            forme: incipit::forme::FormeRef::Identity(*graph.as_uuid()),
        })
    }

    pub fn ensure_identity_forme_for_pane(&mut self, pane: PaneId) -> Option<FormeRuntimeKey> {
        let key = self.forme_for_pane(pane)?;
        self.forme_runtimes.get_or_create(key.graph, key.forme);
        Some(key)
    }

    pub fn workbench_for_pane(&self, pane: PaneId) -> Option<&platen::Workbench> {
        let key = self.forme_for_pane(pane)?;
        self.forme_runtimes
            .get(key.graph, key.forme)
            .map(|runtime| &runtime.workbench)
    }

    pub fn workbench_for_pane_mut(&mut self, pane: PaneId) -> Option<&mut platen::Workbench> {
        let key = self.ensure_identity_forme_for_pane(pane)?;
        Some(
            &mut self
                .forme_runtimes
                .get_or_create(key.graph, key.forme)
                .workbench,
        )
    }

    pub fn active_workbench(&self) -> Option<&platen::Workbench> {
        self.workbench_owner_pane()
            .and_then(|pane| self.workbench_for_pane(pane))
    }

    pub fn follower_context(&self, pane: PaneId) -> Option<PaneContext> {
        if self.has_pane_binding(pane) {
            return self.pane_bound_context(pane);
        }
        self.pane_context.resolve_context(
            pane,
            &crate::panes::ContextBinding::FocusedInOwnSpace,
            SourceSelector::Graph,
        )
    }

    pub fn followed_record(&self, pane: PaneId) -> Option<&cambium::SurfaceRecord> {
        let binding = self
            .pane_binding_spec(pane)
            .map_or(crate::panes::ContextBinding::FocusedInOwnSpace, |spec| {
                spec.context
            });
        self.pane_context.resolve_record(pane, &binding)
    }

    pub fn followed_record_source(&self, pane: PaneId) -> Option<PaneId> {
        let binding = self
            .pane_binding_spec(pane)
            .map_or(crate::panes::ContextBinding::FocusedInOwnSpace, |spec| {
                spec.context
            });
        self.pane_context.resolve_record_source(pane, &binding)
    }

    pub fn followed_actions(
        &self,
        pane: PaneId,
    ) -> Option<(PaneId, uuid::Uuid, &cambium::SurfaceActions)> {
        let binding = self
            .pane_binding_spec(pane)
            .map_or(crate::panes::ContextBinding::FocusedInOwnSpace, |spec| {
                spec.context
            });
        self.pane_context.resolve_actions(pane, &binding)
    }

    pub fn publish_surface_actions(
        &mut self,
        pane: PaneId,
        actions: Option<cambium::SurfaceActions>,
    ) -> bool {
        self.pane_context.publish_actions(pane, actions)
    }

    pub fn publish_surface_record(
        &mut self,
        pane: PaneId,
        record: Option<cambium::SurfaceRecord>,
    ) -> bool {
        let changed = self.pane_context.publish_record(pane, record);
        if self.active_pane == Some(pane) {
            self.pane_context.focus(pane);
        }
        changed
    }

    pub fn publish_graph_context(&mut self, pane: PaneId) -> Option<PaneContext> {
        let key = self.forme_for_pane(pane)?;
        let context = PaneContext {
            graph: Some(key.graph),
            forme: Some(key.forme),
            member: self.graph_views.focused_member(pane),
            session: self
                .graph_runtimes
                .get(key.graph)
                .and_then(|runtime| runtime.session),
        };
        self.publish_pane_context(pane, context);
        Some(context)
    }

    pub fn publish_member_context(
        &mut self,
        pane: PaneId,
        member: Option<uuid::Uuid>,
    ) -> Option<PaneContext> {
        let key = self.forme_for_pane(pane)?;
        let context = PaneContext {
            graph: Some(key.graph),
            forme: Some(key.forme),
            member,
            session: self
                .graph_runtimes
                .get(key.graph)
                .and_then(|runtime| runtime.session),
        };
        self.publish_pane_context(pane, context);
        Some(context)
    }

    pub(super) fn publish_pane_context(&mut self, pane: PaneId, context: PaneContext) {
        let space = match self.space_of(pane) {
            Some(SpaceRef::Primary) => SpaceId::new("primary"),
            Some(SpaceRef::Lens(ordinal)) => SpaceId::new(format!("lens-{ordinal}")),
            None => return,
        };
        self.pane_context.place(pane, space);
        self.pane_context.publish(pane, context);
        if self.active_pane.is_none_or(|active| active == pane) {
            self.pane_context.focus(pane);
        }
    }

    pub fn index_pane_spaces(&mut self) {
        let panes: Vec<_> = self
            .frisket
            .iter_leaves()
            .map(|(pane, _, _)| (pane, SpaceId::new("primary")))
            .chain(self.lenses.iter().enumerate().flat_map(|(ordinal, space)| {
                space.iter().flat_map(move |layout| {
                    layout
                        .iter_leaves()
                        .map(move |(pane, _, _)| (pane, SpaceId::new(format!("lens-{ordinal}"))))
                })
            }))
            .collect();
        self.pane_context
            .retain_panes(&panes.iter().map(|(pane, _)| *pane).collect());
        for (pane, space) in panes {
            self.pane_context.place(pane, space);
        }
    }

    pub fn with_graph_pane<R>(
        &mut self,
        pane: PaneId,
        operation: impl FnOnce(&mut cartography::canvas::Canvas) -> R,
    ) -> Option<R> {
        let graph = self.graph_for_pane(pane)?;
        self.graph_views.bind_graph(pane, graph);
        if let Some(id) = self.graph_views.installed_forme(pane).or_else(|| {
            self.forme_for_pane(pane).map(|key| match key.forme {
                incipit::forme::FormeRef::Identity(id) => id,
                incipit::forme::FormeRef::Stored(id) => id.as_uuid(),
            })
        }) {
            let place = crate::scope_navigation::ScopePlace {
                level: crate::scope_navigation::ScopeLevel::Forme(id),
                graph,
                root: None,
                focus: None,
                contexts: None,
            };
            let region = self.scope_forme_region(&place);
            self.graph_views.set_forme_region(pane, region);
            if self.graph_views.forme_scope(pane) == Some(id) {
                let members = self
                    .scope_forme_reader(&place)
                    .map(|p| self.workbench_documents(p))
                    .unwrap_or_default();
                self.graph_views.set_forme_scope(pane, id, members);
            }
        }
        let result = {
            let canvas = self.graph_runtimes.canvas_mut(graph)?;
            self.graph_views.install(pane, canvas);
            let result = operation(canvas);
            self.graph_views.stash(pane, canvas);
            result
        };
        self.publish_graph_context(pane);
        Some(result)
    }

    pub fn pane_window_slot(&self, pane: PaneId) -> usize {
        if self.frisket.iter_leaves().any(|(id, _, _)| id == pane) {
            return 0;
        }
        self.lenses
            .iter()
            .position(|layout| {
                layout
                    .as_ref()
                    .is_some_and(|layout| layout.iter_leaves().any(|(id, _, _)| id == pane))
            })
            .map_or(0, |ordinal| ordinal + 1)
    }

    pub fn pane_layout_scale(&self, pane: PaneId) -> f32 {
        self.shell_chrome_config()
            .layout_scale(self.pane_window_slot(pane))
    }

    pub(super) fn logical(&self, pane: PaneId, x: f32, y: f32) -> (f32, f32) {
        let scale = self.pane_layout_scale(pane);
        (x / scale, y / scale)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn sheet_theme(&self) -> (sheet_leaf::SheetTheme, sheet_leaf::ColorF) {
        use sheet_leaf::surface_theme::{from_surface, ground_of, surface_of};
        let appearance = &self.shell.chrome().appearance;
        let builtin = tabard::ThemePresentation::AuthoredStylesheet(Vec::new());
        let palette = tabard::presentation_palette(
            appearance.theme_presentation.as_ref().unwrap_or(&builtin),
            &appearance.tabard_mode(),
            tabard::theme::registry::THEME_ID_DEFAULT,
        );
        let surface = surface_of(&palette);
        (from_surface(&surface), ground_of(&surface))
    }

    pub fn map_theme(&mut self) -> Option<cartography::canvas::CanvasTheme> {
        self.map_theme.resolve(&self.shell.chrome().appearance)
    }
}
