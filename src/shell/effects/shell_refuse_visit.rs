use super::*;

impl Shell {
    pub(in super::super) fn persist_settings_pane_record(
        &mut self,
        pane: crate::panes::PaneId,
    ) -> Result<(), String> {
        persist_settings_pane_layout(&mut self.app, pane)
    }

    pub(in super::super) fn settings_pane_record_result(
        &mut self,
        pane: crate::panes::PaneId,
        request_id: uuid::Uuid,
        result: Result<(), String>,
    ) {
        if let Some(view) = self.renderers.settings.get_mut(&pane) {
            view.arrangement_saved(request_id, result);
        }
    }

    pub(super) fn refuse_visit(&mut self, node: uuid::Uuid, url: &str, reason: &str) {
        self.app.note_place_refusal(format!("{url}: {reason}"));
        let effects = self.app.apply_update(Update::ContentFailed {
            node,
            error: format!("this mere cannot reach the document at {url}: {reason}"),
        });
        self.run_effects(effects);
        self.knot_visit_refusals
            .retain(|facts| facts.address != url);
        self.knot_visit_refusals
            .push(crate::observe::KnotDocumentFacts {
                address: url.to_string(),
                holder: crate::knot_authoring::parse_place_held_address(url)
                    .map(|(root, _)| crate::place::hex32(&root)),
                status: "refused".into(),
                derived_digest: None,
                retained_selection: None,
            });
    }

    pub(in super::super) fn apply_document_visit(
        &mut self,
        holder_root: [u8; 32],
        result: Result<Box<crate::place::lanes::HolderDial>, String>,
    ) {
        let waiting: Vec<(uuid::Uuid, String)> = {
            let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending_visit_spawns)
                .into_iter()
                .partition(|(root, _, _)| *root == holder_root);
            self.pending_visit_spawns = rest;
            mine.into_iter().map(|(_, node, url)| (node, url)).collect()
        };
        let proxy = self.proxy.clone();
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(move || {
            let _ = proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        let opened = result.and_then(|dial| crate::knot_authoring::visit_holder(*dial, wake));
        match opened {
            Ok(hub) => {
                if let Ok(mut visits) = self.knot_visits.lock() {
                    visits.insert_holder(holder_root, hub);
                }
                for (node, url) in waiting {
                    self.run_effects(vec![crate::action::Effect::SpawnContent { node, url }]);
                }
            },
            Err(error) => {
                for (node, url) in waiting {
                    self.refuse_visit(node, &url, &error);
                }
            },
        }
    }

    pub(in super::super) fn refresh_knot_documents(&mut self) {
        let local_root = match &self.app.place {
            crate::place::PlaceState::Offline { snapshot, .. } => Some(snapshot.personae_root),
            _ => None,
        };
        if let Ok(mut visits) = self.knot_visits.lock() {
            visits.set_local_root(local_root);
        }
        let mut facts: Vec<crate::observe::KnotDocumentFacts> = self
            .content_sessions
            .sessions()
            .filter_map(|session| {
                let knot = session
                    .as_any_ref()
                    .downcast_ref::<crate::knot_authoring::KnotDocumentSession>()?;
                Some(crate::observe::KnotDocumentFacts {
                    address: knot.address().to_string(),
                    holder: knot.holder(),
                    status: knot.hold_status().to_string(),
                    derived_digest: Some(knot.derived_digest()),
                    retained_selection: knot.retained_selection(),
                })
            })
            .collect();
        let refused: Vec<crate::observe::KnotDocumentFacts> = self
            .knot_visit_refusals
            .iter()
            .filter(|refusal| !facts.iter().any(|open| open.address == refusal.address))
            .cloned()
            .collect();
        facts.extend(refused);
        facts.sort_by(|left, right| left.address.cmp(&right.address));
        self.app.set_knot_documents(facts);
    }

    pub(in super::super) fn release_place_worker(&mut self) {
        if let Err(error) = self.release_place_worker_result() {
            tracing::warn!(%error, "place worker release ack timed out");
        }
    }

    pub(super) fn release_place_worker_result(&mut self) -> Result<(), String> {
        if let Ok(mut visits) = self.knot_visits.lock() {
            visits.clear();
        }
        self.pending_visit_spawns.clear();
        self.knot_visit_refusals.clear();
        let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
        self.place_handle
            .command(crate::place::worker::PlaceWorkerCommand::Release(ack_tx));
        if ack_rx
            .recv_timeout(std::time::Duration::from_millis(1500))
            .is_err()
        {
            return Err("place worker release acknowledgement timed out".into());
        }
        Ok(())
    }
}

fn persist_settings_pane_layout(
    app: &mut crate::app::App,
    pane: crate::panes::PaneId,
) -> Result<(), String> {
    let space = app
        .space_of(pane)
        .ok_or_else(|| "Settings pane is no longer placed".to_owned())?;
    app.ensure_shared_space(space)?;
    let layout = app
        .space(space)
        .ok_or_else(|| "Settings pane window is closed".to_owned())?;
    let session_dir = app.session_dir();
    match space {
        crate::action::SpaceRef::Primary => crate::panes::store::save_primary(
            &session_dir,
            layout,
            app.active_pane,
            Some(app.next_pane_id),
            app.primary_publisher(),
        )
        .map_err(|error| format!("Could not persist Settings pane frame: {error}")),
        crate::action::SpaceRef::Lens(_) => {
            crate::panes::store::save_lens_spaces(&session_dir, &app.lenses)
                .map_err(|error| format!("Could not persist Settings pane window: {error}"))
        },
    }
}

#[cfg(test)]
mod settings_record_persistence_tests {
    use super::*;
    use crate::{
        action::{Action, Effect},
        app::App,
        panes::{PaneContent, PaneId, PaneKindId, PaneViewState},
    };

    fn app_with_settings(root: &std::path::Path) -> (App, PaneId) {
        let mut app = App::test_stub_at(root.to_path_buf());
        app.update(Action::SummonPane(PaneKindId::new(
            crate::panes::kind::SETTINGS,
        )));
        let pane = app.frisket.iter_leaves().find_map(|(id, content, _)| {
            matches!(content, PaneContent::Registered(kind) if kind.as_str() == crate::panes::kind::SETTINGS)
                .then_some(id)
        }).expect("summoned settings pane");
        let admission = app.settings_pane_record_admission(pane).unwrap();
        let request_id = uuid::Uuid::new_v4();
        let effects = app.update(Action::SetSettingsPaneRecord((
            pane,
            admission,
            request_id,
            crate::panes::PaneConfig::empty("turnstone.settings.config"),
            PaneViewState::empty("turnstone.settings.view"),
        )));
        assert!(effects.contains(&Effect::PersistSettingsPaneRecord { pane, request_id }));
        (app, pane)
    }

    #[test]
    fn settings_record_persistence_reports_frame_write_failure() {
        let root = tempfile::tempdir().unwrap();
        let (mut app, pane) = app_with_settings(root.path());
        let blocker = root.path().join("not-a-directory");
        std::fs::write(&blocker, b"block parent creation").unwrap();
        app.data_root = blocker.join("child");
        let error = persist_settings_pane_layout(&mut app, pane).unwrap_err();
        assert!(error.contains("Could not persist Settings pane frame"));
    }
}
