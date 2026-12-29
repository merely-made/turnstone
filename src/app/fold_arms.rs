use super::*;

impl App {
    pub(crate) fn graph_command_pane(&self) -> Option<PaneId> {
        let pane = self
            .focused_graph_pane()
            .or(self.active_pane)
            .unwrap_or_else(|| self.default_graph_pane());
        (self.pane_content(pane) == Some(&PaneContent::Orrery)).then_some(pane)
    }

    pub(super) fn edit_command_pane_camera(
        &mut self,
        operation: impl Fn(&mut cartography::canvas::Canvas),
    ) -> Vec<Effect> {
        let saved = self
            .graph_command_pane()
            .and_then(|pane| self.with_graph_pane(pane, &operation))
            .is_some();
        if !saved {
            operation(&mut *self.graph_runtimes);
        }
        vec![Effect::Redraw]
    }

    pub(super) fn toggle_command_pane_height_by_degree(&mut self) -> Vec<Effect> {
        let graph = self
            .graph_command_pane()
            .and_then(|pane| self.graph_for_pane(pane))
            .filter(|graph| self.graph_runtimes.canvas(*graph).is_some())
            .unwrap_or_else(|| self.graph_runtimes.active_graph());
        if let Some(canvas) = self.graph_runtimes.canvas_mut(graph) {
            let on = !canvas.height_by_degree();
            canvas.set_height_by_degree(on);
        }
        vec![Effect::Redraw]
    }

    pub(crate) fn command_pane_is_isometric(&self) -> bool {
        self.graph_command_pane()
            .and_then(|pane| self.graph_views.viewport(pane))
            .map_or_else(
                || self.graph_runtimes.is_isometric(),
                |viewport| viewport.tilt < 1.0,
            )
    }

    pub(super) fn edit_graph_folds(&mut self, action: Action) -> Vec<Effect> {
        let Some(pane) = self.graph_command_pane() else {
            return vec![];
        };
        let Some(graph) = self.graph_for_pane(pane) else {
            return vec![];
        };
        let Some(runtime) = self.graph_runtimes.get(graph) else {
            return vec![];
        };
        let writable = runtime.session.is_some_and(|session| {
            let dir = crate::session::session_dir(&self.data_root, session);
            runtime.persistence.placement_for(&dir).is_ok()
        });
        if runtime.view.read_only || !writable {
            self.note(crate::observe::AppEvent::InteractionMissed {
                what: "graph-fold",
                target: "saved fold sidecar or session write authority refused; preserved intact"
                    .into(),
            });
            return vec![];
        }
        let changed = self
            .with_graph_pane(pane, |canvas| match action {
                Action::FoldSelection => canvas
                    .fold_selected(crate::scene_state::scope(graph))
                    .is_some(),
                Action::ExpandFold => canvas.expand_selected_fold(),
                Action::ExpandAllFolds => {
                    let ids: Vec<_> = canvas.fold_records().iter().map(|r| r.id.clone()).collect();
                    ids.iter()
                        .fold(false, |changed, id| canvas.expand_fold(id) || changed)
                },
                Action::UndoFold => canvas.undo_fold(),
                Action::RedoFold => canvas.redo_fold(),
                _ => false,
            })
            .unwrap_or(false);
        if changed {
            vec![Effect::SaveGraphFolds { graph }, Effect::Redraw]
        } else {
            vec![]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> App {
        let mut app = App::test_stub();
        let pane = app.default_graph_pane();
        app.with_graph_pane(pane, |canvas| {
            canvas.visit("mere://fold-a");
            canvas.visit("mere://fold-b");
            let members: Vec<_> = canvas.graph().nodes().map(|(_, n)| n.id).collect();
            canvas.set_selected_members(&members);
            canvas.set_physics_paused(true);
        });
        app.focus = FocusTarget::Graph(pane);
        app
    }
    #[test]
    fn product_commands_retain_graph_positions_and_have_reversible_history() {
        let mut app = fixture();
        let truth = serde_json::to_value(app.graph_runtimes.graph().to_snapshot_at(0)).unwrap();
        let pane = app.default_graph_pane();
        let graph = app.graph_for_pane(pane).unwrap();
        let positions = |app: &App| {
            assert!(app.graph_runtimes.physics_paused());
            app.graph_runtimes
                .graph()
                .nodes()
                .map(|(k, _)| app.graph_runtimes.world_position_of(k).unwrap())
                .collect::<Vec<_>>()
        };
        let before = positions(&app);
        let effects = app.update(Action::FoldSelection);
        assert!(
            effects
                .iter()
                .any(|e| matches!(e, Effect::SaveGraphFolds { graph: owner } if *owner == graph))
        );
        let records = app.graph_runtimes.fold_records().to_vec();
        assert_eq!(records.len(), 1);
        assert_eq!(positions(&app), before);
        app.update(Action::UndoFold);
        assert!(app.graph_runtimes.fold_records().is_empty());
        assert_eq!(positions(&app), before);
        app.update(Action::RedoFold);
        assert_eq!(app.graph_runtimes.fold_records(), records);
        assert_eq!(positions(&app), before);

        // Explicit expansion clears a corridor even with physics paused
        // (shared view D8/D9). Undo restores the fold, not a second layout.
        app.update(Action::ExpandAllFolds);
        assert!(app.graph_runtimes.fold_records().is_empty());
        let expanded = positions(&app);
        app.update(Action::UndoFold);
        assert_eq!(app.graph_runtimes.fold_records(), records);
        let after = serde_json::to_value(app.graph_runtimes.graph().to_snapshot_at(0)).unwrap();
        assert_eq!(truth, after);
        assert_eq!(positions(&app), expanded);
        app.update(Action::RedoFold);
        assert!(app.graph_runtimes.fold_records().is_empty());
        app.graph_runtimes.apply_strategy_to_view();
        assert_eq!(positions(&app), expanded);
    }

    #[test]
    fn paused_expansion_clears_overlapping_cards_without_moving_a_pin() {
        let mut app = fixture();
        let canvas = &mut *app.graph_runtimes;
        let cards: Vec<_> = canvas.graph().nodes().map(|(k, n)| (k, n.id)).collect();
        let [(a, first), (b, second)] = cards[..] else {
            panic!("expected two cards");
        };
        assert!(canvas.set_member_role(first, Some(cartography::canvas::Role::Pinned)));
        canvas.seed_cartography([(first, (80., 60.)), (second, (80., 60.))]);
        let pin = canvas.world_position_of(a).unwrap();
        assert_eq!(canvas.world_position_of(b), Some(pin));
        app.update(Action::FoldSelection);
        assert_eq!(app.graph_runtimes.fold_records().len(), 1);
        app.update(Action::ExpandAllFolds);
        let canvas = &mut *app.graph_runtimes;
        assert!(canvas.fold_records().is_empty());
        assert!(canvas.physics_paused());
        canvas.apply_strategy_to_view();
        assert_eq!(canvas.world_position_of(a), Some(pin));
        let other = canvas.world_position_of(b).unwrap();
        assert!((other - pin).length() >= (canvas.node_size(a) + canvas.node_size(b)) / 2.0);
    }
    #[test]
    fn unsupported_saved_state_refuses_edit_and_reports_it() {
        let mut app = fixture();
        let graph = app.graph_runtimes.active_graph();
        app.graph_runtimes.get_mut(graph).unwrap().view.read_only = true;
        assert!(app.update(Action::FoldSelection).is_empty());
        assert!(app.graph_runtimes.fold_records().is_empty());
        assert!(app.take_events().iter().any(|e| matches!(
            e,
            AppEvent::InteractionMissed {
                what: "graph-fold",
                ..
            }
        )));
    }
    #[test]
    fn commands_resolve_pane_graph_even_when_compatibility_cursor_differs() {
        let mut app = fixture();
        let owner = app.graph_for_pane(app.default_graph_pane()).unwrap();
        let other = GraphId::from_uuid(uuid::Uuid::new_v4());
        app.graph_runtimes
            .activate_or_insert(other, None, cartography::canvas::Canvas::new());
        let effects = app.update(Action::FoldSelection);
        assert!(
            effects
                .iter()
                .any(|e| matches!(e,Effect::SaveGraphFolds{graph} if *graph==owner))
        );
        assert_eq!(
            app.graph_runtimes
                .canvas(owner)
                .unwrap()
                .fold_records()
                .len(),
            1
        );
        assert!(
            app.graph_runtimes
                .canvas(other)
                .unwrap()
                .fold_records()
                .is_empty()
        );
    }
    #[test]
    fn a_single_member_and_unbound_session_cannot_create_a_durable_fold() {
        let mut app = fixture();
        let pane = app.default_graph_pane();
        app.with_graph_pane(pane, |c| {
            c.clear_selection();
            c.select_by_url("mere://fold-a");
        });
        assert!(app.update(Action::FoldSelection).is_empty());
        assert!(app.graph_runtimes.fold_records().is_empty());
        app.with_graph_pane(pane, |c| {
            let members: Vec<_> = c.graph().nodes().map(|(_, n)| n.id).collect();
            c.set_selected_members(&members);
        });
        let graph = app.graph_for_pane(pane).unwrap();
        app.graph_runtimes.get_mut(graph).unwrap().persistence =
            crate::session_persistence::SessionPersistence::Unbound;
        assert!(app.update(Action::FoldSelection).is_empty());
        assert!(app.graph_runtimes.fold_records().is_empty());
    }
    #[test]
    fn fit_command_survives_the_next_pane_viewport_install() {
        let mut app = fixture();
        let pane = app.default_graph_pane();
        app.with_graph_pane(pane, |canvas| {
            let mut viewport = canvas.viewport();
            viewport.offset = (9000.0, -7000.0);
            canvas.set_viewport(viewport);
        });
        app.update(Action::FitView);
        let fitted = app.graph_views.viewport(pane).unwrap();
        assert_ne!(fitted.offset, (9000.0, -7000.0));
        app.with_graph_pane(pane, |canvas| assert_eq!(canvas.viewport(), fitted));
    }
    #[test]
    fn camera_commands_survive_the_next_pane_viewport_install() {
        let mut app = fixture();
        let pane = app.default_graph_pane();
        let yaw = app
            .with_graph_pane(pane, |canvas| {
                assert!(!canvas.is_isometric());
                canvas.yaw()
            })
            .unwrap();
        app.update(Action::ToggleIsometric);
        app.update(Action::OrbitBy(0.25));
        app.with_graph_pane(pane, |canvas| {
            assert!(canvas.is_isometric(), "the next install kept the tilt");
            assert_eq!(canvas.yaw(), yaw + 0.25);
        });
        let tilt = app.graph_views.viewport(pane).unwrap().tilt;
        app.update(Action::TiltBy(-0.1));
        app.with_graph_pane(pane, |canvas| assert!(canvas.tilt() < tilt));
    }
    #[test]
    fn height_by_degree_flips_the_command_panes_graph_not_the_cursor() {
        let mut app = fixture();
        let pane = app.default_graph_pane();
        let graph = app.graph_for_pane(pane).unwrap();
        let cursor = GraphId::new();
        app.graph_runtimes
            .activate_or_insert(cursor, None, cartography::canvas::Canvas::new());
        assert!(app.graph_runtimes.activate(cursor));
        let before = app.graph_runtimes.canvas(graph).unwrap().height_by_degree();
        app.update(Action::ToggleHeightByDegree);
        assert_eq!(app.graph_runtimes.canvas(graph).unwrap().height_by_degree(), !before);
        assert!(!app.graph_runtimes.canvas(cursor).unwrap().height_by_degree());
        app.with_graph_pane(pane, |canvas| assert_eq!(canvas.height_by_degree(), !before));
    }
    #[test]
    fn adopt_restores_explicit_pause_after_scene_and_layout() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::test_stub_at(dir.path().to_path_buf());
        let id = app.session_id;
        app.sessions.insert(pandect::GraphSessionManifest::new(
            id,
            GraphId::from_uuid(*id.as_uuid()),
        ));
        let session_dir = app.session_dir();
        std::fs::create_dir_all(&session_dir).unwrap();
        if let Err(error) = app.persist_owned_graph() {
            tracing::warn!(%error, "fold graph checkpoint was refused");
        }
        app.graph_runtimes.set_physics_paused(true);
        app.refresh_facets();
        crate::session::save_node_facets(&session_dir, app.graph_runtimes.facets());
        app.graph_runtimes.set_physics_paused(false);
        app.adopt_session(id);
        assert!(app.graph_runtimes.physics_paused());
        let facets = crate::session::load_node_facets(&session_dir).unwrap();
        let scene = crate::scene_state::read_scene(&facets, *app.container_id().as_ref().unwrap())
            .unwrap()
            .unwrap();
        assert!(scene.physics_paused);
    }
}
