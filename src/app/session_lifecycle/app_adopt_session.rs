use super::*;

impl App {
    pub fn adopt_session(&mut self, id: crate::panes::SessionId) -> Vec<Effect> {
        self.save_waiting_reading();
        self.sheet = None;
        self.shared_difference = None;
        self.clear_private_research();
        self.research.invalidate_projection();
        self.behavior_binding = None;
        self.session_id = id;
        self.await_source_capture_revalidation(id);
        self.saved_sources = Default::default();
        self.research_search = Default::default();
        self.saved_readers.clear();
        self.research_clip_readers.clear();
        self.physics_refusal = None;
        let graph = self
            .sessions
            .get(id)
            .map(|manifest| manifest.root_graph_id)
            .unwrap_or_else(GraphId::nil);
        let sdir = self.session_dir();
        let already_open = self.graph_runtimes.get(graph).is_some_and(|runtime| {
            runtime.session == Some(id) && runtime.persistence.owns_directory(&sdir)
        });
        if already_open {
            self.graph_runtimes.activate(graph);
        } else {
            self.graph_runtimes
                .activate_or_insert(graph, Some(id), Canvas::new());
            self.graph_runtimes.suspend_recording(graph);
            if self.container_id() == Some(uuid::Uuid::nil()) {
                let error = crate::old_form::refusal(
                    &sdir.join(session::manifest_store::MANIFEST_FILE),
                    "a session without a graph id",
                );
                tracing::warn!(%error, "refusing session adoption; disk state remains protected");
                self.refuse_session_adoption(graph, sdir, error);
                return vec![Effect::CancelResearchSearch, Effect::Redraw];
            }
            let writer = match crate::session_persistence::SessionWriteLease::acquire(&sdir) {
                Ok(writer) => writer,
                Err(error) => {
                    let error = format!("session writer lease refused: {error}");
                    tracing::warn!(%error, "refusing session adoption; disk state remains protected");
                    self.refuse_session_adoption(graph, sdir, error);
                    return vec![Effect::CancelResearchSearch, Effect::Redraw];
                },
            };
            let container = self.container_id();
            let loaded = session::try_load_session_graph_locked(&sdir).and_then(|input| {
                if let Some(input) = &input {
                    crate::scene_state::refuse_old_facets(&sdir, input.graph.facets(), container)?;
                }
                Ok(input)
            });
            match loaded {
                Ok(input) => {
                    let (graph, placement) =
                        input
                            .map(|input| (input.graph, input.placement))
                            .unwrap_or_else(|| {
                                (kernel::graph::Graph::new(),
                            Some(pandect::graph_placement::PlacementProfile::RecordedStrataV1))
                            });
                    self.graph_runtimes.adopt_graph(
                        graph,
                        crate::session_persistence::SessionPersistence::writable_with_lease(
                            sdir.clone(),
                            placement,
                            writer,
                        ),
                    );
                },
                Err(error) => {
                    tracing::warn!(%error, "refusing session adoption; disk state remains protected");
                    self.refuse_session_adoption(graph, sdir, error);
                    return vec![Effect::CancelResearchSearch, Effect::Redraw];
                },
            }
        }
        self.graph_runtimes.suspend_recording(graph);
        let primary = match crate::panes::store::load_primary(&sdir) {
            Ok(record) => record,
            Err(error) => {
                let path = crate::panes::store::frame_layout_path(&sdir);
                let error = format!("Cannot restore {}: {error}", path.display());
                self.refuse_session_adoption(graph, sdir, error);
                return vec![Effect::CancelResearchSearch, Effect::Redraw];
            },
        };
        session::record_current_session(&self.data_root, id);
        if self.sessions.update(id, |m| m.touch()) {
            if let Err(err) = self.sessions.flush_dirty() {
                tracing::warn!(%err, "failed to touch the adopted session's manifest");
            }
        }
        self.resident_runs =
            crate::resident_runs::ResidentRuns::with_limits(self.resident_run_storage_limits);
        self.resident_changes = Some(crate::resident_changes::open(&sdir));
        self.resident_run_error = None;
        match crate::resident_runs::load_or_empty_with_limits(
            &sdir,
            self.resident_run_storage_limits,
        ) {
            Ok(mut runs) => {
                let recovered = runs
                    .validate_session(*id.as_uuid())
                    .and_then(|()| runs.mark_interrupted(crate::denizen::now_ms()))
                    .and_then(|()| crate::resident_runs::save(&sdir, &runs));
                match recovered {
                    Ok(()) => self.resident_runs = runs,
                    Err(error) => {
                        self.resident_run_error =
                            Some(format!("cannot recover resident run state: {error}"));
                    },
                }
            },
            Err(error) => {
                self.resident_run_error = Some(error);
            },
        }
        let mut effects = vec![Effect::CancelResearchSearch];
        self.next_place_generation = self.next_place_generation.wrapping_add(1);
        let place_generation = self.next_place_generation;
        let left_mark = session::load_place_left(&sdir);
        self.place = match session::load_place_binding(&sdir) {
            Ok(Some(binding)) if !matches!(left_mark, Ok(None)) => {
                effects.push(Effect::ClosePlace {
                    session: id,
                    generation: place_generation,
                });
                match left_mark {
                    Ok(Some(retained)) => crate::place::PlaceState::Left { binding, retained },
                    Err(error) => {
                        tracing::warn!(%error, "place-left mark failed to load");
                        crate::place::PlaceState::Failed {
                            error: error.to_string(),
                        }
                    },
                    Ok(None) => unreachable!("guarded above"),
                }
            },
            Ok(Some(binding)) => {
                effects.push(Effect::OpenPlace {
                    session: id,
                    generation: place_generation,
                    binding: binding.clone(),
                });
                crate::place::PlaceState::Opening {
                    binding,
                    generation: place_generation,
                }
            },
            Ok(None) => {
                effects.push(Effect::ClosePlace {
                    session: id,
                    generation: place_generation,
                });
                crate::place::PlaceState::Personal
            },
            Err(error) => {
                tracing::warn!(%error, "place binding failed to load");
                effects.push(Effect::ClosePlace {
                    session: id,
                    generation: place_generation,
                });
                crate::place::PlaceState::Failed {
                    error: error.to_string(),
                }
            },
        };
        self.feeds = crate::feed::FeedSubscriptions::load(&sdir);
        self.feeds.reconcile(self.graph_runtimes.graph());
        self.redshank = self.redshank.reopen(&sdir);
        self.redshank_members.clear();
        self.reconcile_redshank_fields();
        if let Some(score) = session::load_projection_score(&sdir) {
            self.graph_runtimes.restore_projection_score(score);
        }
        let pending_scope = self
            .reading
            .scope
            .pending
            .is_some()
            .then(|| std::mem::take(&mut self.reading.scope));
        self.reading =
            crate::reading_view::ReadingState::load_with_limits(&sdir, self.project.forme_limits());
        self.reading.named = crate::panes::named::native::Personal::load(
            &sdir, &self.project.workspace_key(), self.graph_runtimes.active_graph(),
        );
        if let Some(scope) = pending_scope {
            self.reading.scope = scope;
        }
        let mut opened_view = {
            let graph = self.graph_runtimes.active_graph();
            let runtime = self.graph_runtimes.get_mut(graph).expect("active graph");
            runtime.subgraphs = crate::roster_view::SubgraphIndex::open(&sdir);
            crate::scene_state::open_view(&sdir, graph, &mut runtime.canvas)
        };
        self.command_choices = crate::app::palette::migrate_choices(opened_view.commands.clone());
        self.trash = self.sessions.list_trash();
        self.reconcile_feed_tags();
        let mut present: std::collections::BTreeSet<uuid::Uuid> = self
            .graph_runtimes
            .graph()
            .nodes()
            .map(|(_, n)| n.id)
            .collect();
        if let Some(container) = self.container_id() {
            present.insert(container);
        }
        if let Err(error) = self.graph_runtimes.edit_facets(|facets| {
            cartography::arrangement_facets::retain_present_nodes(facets, &present)
        }) {
            tracing::warn!(%error, "orphaned graph facets could not be pruned");
        }
        let classed = match crate::content_classes::reconcile(&mut self.graph_runtimes) {
            Ok(changed) => {
                if changed > 0 {
                    tracing::info!(
                        changed,
                        "founded built-in content classes on restored nodes"
                    );
                    effects.push(Effect::SaveSession);
                }
                Some(self.graph_runtimes.graph().clone())
            },
            Err(error) => {
                tracing::warn!(%error, "content-class reconciliation failed");
                None
            },
        };
        let container = self.container_id();
        let facets = self.graph_runtimes.facets().clone();
        let restored = self
            .graph_runtimes
            .open_saved_scene(&facets, container, None);
        if let Some(error) = &restored.refused {
            tracing::warn!(%error, "saved scene refused; the session opens on its defaults");
            opened_view.state.refuse_scene();
        }
        let has_saved_positions = restored.positions;
        let physics_paused = restored.paused;
        {
            let graph = self.graph_runtimes.active_graph();
            self.graph_runtimes
                .get_mut(graph)
                .expect("active graph")
                .view = opened_view.state;
        }
        self.pending_install = None;
        self.denizens = crate::denizen::rebuild(
            self.graph_runtimes.facets(),
            self.graph_runtimes.graph(),
            &sdir,
            self.personae_root(),
        );
        (
            self.watches,
            self.app_watches,
            self.time_watches,
            self.deadbands,
        ) = crate::denizen::load_watches(&self.session_dir());
        self.omnibar = OmnibarState::default();
        self.history_page = Default::default();
        self.document_find = crate::document_find::DocumentFindState::default();
        self.user_agent_decision = crate::user_agent_decision::UserAgentDecisionState::default();
        self.focus = FocusTarget::Graph(self.default_graph_pane());
        self.active_pane = None;
        self.maximized = None;
        self.roster_tab = 0;
        let publisher = primary.as_ref().and_then(|record| record.publisher());
        let cursor = primary
            .as_ref()
            .map(|record| (record.current, record.next_identity()));
        self.frisket = primary.map(|record| record.layout).unwrap_or_default();
        self.lenses = session::load_lens_spaces(&sdir);
        self.primary_blueprint = None;
        self.lens_blueprints = vec![None; self.lenses.len()];
        let valid_graphs = self
            .sessions
            .iter()
            .map(|(_, manifest)| manifest.root_graph_id)
            .filter(|graph| *graph != GraphId::nil())
            .collect();
        self.frisket.retag_graph_bound_invalid(&valid_graphs, graph);
        for lens in self.lenses.iter_mut().flatten() {
            lens.retag_graph_bound_invalid(&valid_graphs, graph);
        }
        self.index_pane_spaces();
        self.focus = FocusTarget::Graph(self.default_graph_pane());
        for (ordinal, space) in self.lenses.iter().enumerate() {
            if space.is_some() {
                effects.push(Effect::OpenWindow { ordinal });
            }
        }
        self.next_pane_id = self
            .frisket
            .iter_leaves()
            .map(|(id, _, _)| id.0)
            .chain(
                self.lenses
                    .iter()
                    .flatten()
                    .flat_map(|s| s.iter_leaves().map(|(id, _, _)| id.0).collect::<Vec<_>>()),
            )
            .max()
            .unwrap_or(0)
            + 1;
        if let Some((pane, next)) = cursor {
            self.next_pane_id = self.next_pane_id.max(next);
            self.active_pane = Some(pane);
            self.focus = if matches!(self.pane_content(pane), Some(PaneContent::Orrery)) {
                FocusTarget::Graph(pane)
            } else {
                FocusTarget::Pane(pane)
            };
        }
        let present = self
            .graph_runtimes
            .graph()
            .nodes()
            .map(|(_, n)| n.id)
            .collect();
        let primary_graph_pane = self.default_graph_pane();
        match session::load_workbench(&sdir, &present, self.project.forme_limits()) {
            Ok(layout) => {
                if let Some(workbench) = self.workbench_for_pane_mut(primary_graph_pane) {
                    *workbench = layout;
                }
                let active: Vec<_> = self.reading.active.values().copied().collect();
                for target in active {
                    let valid = if target.detached {
                        self.pane_content(target.pane) == Some(&PaneContent::Tile(target.member))
                    } else {
                        self.workbench_for_pane(target.pane).is_some_and(|w| {
                            w.has_tile(target.id())
                                && w.document_for_view(target.id()) == target.member
                        })
                    };
                    if valid {
                        self.publish_member_context(target.pane, Some(target.member));
                    } else {
                        self.reading.active.remove(&target.pane);
                    }
                }
            },
            Err(reason) => {
                self.reading.workbench_error = Some(reason.clone());
                self.refuse_workbench(reason);
            },
        }
        self.history = backstep::nav::History::new(
            self.graph_runtimes
                .focused_url()
                .map(str::to_string)
                .unwrap_or_default(),
        );
        if self.graph_runtimes.focused_member().is_none()
            && let Some(last) = crate::session::recent_visited_urls(self.graph_runtimes.graph(), 1)
                .into_iter()
                .next()
        {
            self.graph_runtimes.select_by_url(&last);
        }
        self.graph_runtimes.center_on_selected();
        let active_graph = self.graph_runtimes.active_graph();
        for (pane, content, graph) in self.frisket.iter_leaves().chain(
            self.lenses
                .iter()
                .flatten()
                .flat_map(|space| space.iter_leaves()),
        ) {
            if matches!(content, PaneContent::Orrery) {
                let opened = self.graph_views.bind_graph(pane, graph);
                if opened || graph == active_graph {
                    self.graph_views.request_fit(pane);
                }
            }
        }
        if let Some(pane) = self.graph_pane_for_navigation(active_graph)
            && let Some(canvas) = self.graph_runtimes.canvas_mut(active_graph)
        {
            self.graph_views.install(pane, canvas);
            self.publish_graph_context(pane);
        }
        self.restore_publisher(publisher);
        self.browser = crate::session::web_facets::read_web_states(self.graph_runtimes.facets());
        self.spare_sites();
        let active = self.graph_runtimes.active_graph();
        if let Some(runtime) = self.graph_runtimes.get_mut(active) {
            runtime.settled =
                classed.map(|graph| crate::app::Settled::new(graph.into(), self.browser.clone()));
        }
        self.removed.clear();
        self.removed_in = None;
        self.content = ContentStates::default();
        self.link_preview = None;
        self.page_askers = Default::default();
        self.page_windows = Default::default();
        for (_, node) in self.graph_runtimes.graph().nodes() {
            if self.browser.get(node.id).is_some_and(|b| b.content_on) {
                self.content.note_requested(node.id);
                effects.push(Effect::SpawnContent {
                    node: node.id,
                    url: node.url().to_string(),
                });
            }
        }
        if let Some(paused) = physics_paused {
            self.graph_runtimes.set_physics_paused(paused);
        }
        let graph = self.graph_runtimes.active_graph();
        let runtime = self
            .graph_runtimes
            .get_mut(graph)
            .expect("adopted graph runtime");
        runtime.scene_restore_pending = physics_paused == Some(true)
            && has_saved_positions
            && runtime.canvas.layout_strategy().is_some();
        self.window_count = 1;
        if let Err(error) = self.bind_behavior_journal() {
            self.refuse_behavior(error);
        }
        let label = self.session_label(id);
        self.events.push(AppEvent::SessionSwitched(label));
        effects.extend(self.restore_scope_after_session());
        effects.push(Effect::Redraw);
        effects
    }

    pub(crate) fn session_load_refused(&self) -> bool {
        matches!(
            self.graph_runtimes.active_persistence(),
            crate::session_persistence::SessionPersistence::Refused { .. }
        )
    }
}
