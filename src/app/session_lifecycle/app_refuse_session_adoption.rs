// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl App {
    pub(super) fn refuse_session_adoption(
        &mut self,
        graph: GraphId,
        directory: PathBuf,
        error: String,
    ) {
        self.graph_runtimes.adopt_graph(
            kernel::graph::Graph::new(),
            crate::session_persistence::SessionPersistence::refused(directory, error.clone()),
        );
        self.next_place_generation = self.next_place_generation.wrapping_add(1);
        self.place = crate::place::PlaceState::Failed {
            error: error.clone(),
        };
        self.feeds = Default::default();
        self.redshank = self.redshank.suspended();
        self.redshank_members.clear();
        self.browser = Default::default();
        self.content = ContentStates::default();
        self.removed.clear();
        self.resident_runs = Default::default();
        self.resident_run_error = Some(error.clone());
        self.events.push(AppEvent::SessionLoadRefused { error });
        self.graph_runtimes.suspend_recording(graph);
    }

    pub(crate) fn persist_session_graph(&mut self) -> std::io::Result<()> {
        let directory = self.session_dir();
        self.graph_runtimes
            .active_persistence()
            .placement_for(&directory)?;
        self.refresh_browser_states();
        self.refresh_facets();
        crate::content_classes::reconcile(&mut self.graph_runtimes)
            .map_err(std::io::Error::other)?;
        // Persist the sidecar's read status before its Surface projection. An
        // error is observable and stops this save rather than reporting success.
        self.feeds.save(&directory)?;
        self.persist_owned_graph()
    }

    pub(crate) fn persist_owned_graph(&self) -> std::io::Result<()> {
        let graph = self.graph_runtimes.active_graph();
        self.save_loaded_graph_snapshot(graph, &self.session_dir())
    }

    pub(crate) fn graph_snapshot_save_effect(&self, graph: GraphId) -> Option<Effect> {
        if graph == self.graph_runtimes.active_graph() {
            return Some(Effect::SaveSession);
        }
        let owner = self.graph_runtimes.get(graph)?;
        let session = owner.session?;
        let directory = session::session_dir(&self.data_root, session);
        owner
            .persistence
            .owns_directory(&directory)
            .then_some(Effect::SaveGraphSnapshot {
                graph,
                runtime: owner.instance,
                session,
            })
    }

    pub(crate) fn persist_bound_graph_snapshot(
        &self,
        graph: GraphId,
        runtime: uuid::Uuid,
        session: SessionId,
    ) -> std::io::Result<()> {
        self.graph_runtimes
            .get(graph)
            .filter(|owner| owner.instance == runtime && owner.session == Some(session))
            .ok_or_else(|| std::io::Error::other("session graph owner changed before saving"))?;
        self.save_loaded_graph_snapshot(graph, &session::session_dir(&self.data_root, session))
    }

    fn save_loaded_graph_snapshot(
        &self,
        graph: GraphId,
        directory: &std::path::Path,
    ) -> std::io::Result<()> {
        let owner = self
            .graph_runtimes
            .get(graph)
            .ok_or_else(|| std::io::Error::other("session graph owner is unavailable"))?;
        let graph = owner.canvas.graph();
        owner.persistence.save_graph_with(
            directory,
            graph,
            || pandect::save_node_facets(directory, graph.facets()),
            |placement| {
                crate::session_graph_file::save_profiled(
                    &directory.join(pandect::session_graph_store::GRAPH_FILE),
                    graph,
                    placement,
                )
            },
        )
    }

    /// Refresh the browser-state sidecar from live truth before a save
    /// (rung 6): each graph node's `content_on` mirrors its content
    /// lifecycle (live or in flight), and entries for vanished nodes drop.
    pub fn refresh_browser_states(&mut self) {
        use crate::content::NodeContent;
        let present: std::collections::HashSet<uuid::Uuid> = self
            .graph_runtimes
            .graph()
            .nodes()
            .map(|(_, n)| n.id)
            .collect();
        let stale: Vec<uuid::Uuid> = self
            .browser
            .nodes
            .keys()
            .copied()
            .filter(|id| !present.contains(id))
            .collect();
        for id in stale {
            self.browser.remove(id);
        }
        for id in present {
            let on = matches!(
                self.content.get(id),
                Some(
                    NodeContent::Live
                        | NodeContent::Requested
                        | NodeContent::AwaitingInput
                        | NodeContent::AwaitingCustody
                        | NodeContent::AwaitingIdentity
                        | NodeContent::AwaitingTrust
                        | NodeContent::NoView
                )
            );
            if on || self.browser.get(id).is_some() {
                self.browser.entry(id).content_on = on;
            }
        }
    }

    pub(in super::super) fn recover_session(&mut self, id: SessionId) -> Vec<Effect> {
        // Overmap O3 recovery: the trashed directory moves back whole
        // (graph + facets + bin), the manifest re-lists, and the
        // ordinary switch adopts it — same identity by construction.
        match self.sessions.restore_from_trash(id) {
            Ok(true) => {
                self.trash = self.sessions.list_trash();
                self.events
                    .push(AppEvent::SessionRecovered(self.session_label(id)));
                vec![Effect::SwitchSession { id }]
            },
            Ok(false) => {
                tracing::warn!(session = %id.as_uuid(), "no trash entry to recover");
                vec![Effect::Redraw]
            },
            Err(err) => {
                tracing::warn!(%err, "failed to recover the trashed session");
                vec![Effect::Redraw]
            },
        }
    }

    pub(in super::super) fn close_session(&mut self) -> Vec<Effect> {
        // Trash the current session, then land on the newest remaining
        // one; if it was the last, mint a fresh empty session. Either
        // way the switch effect saves nothing for the trashed session
        // (it is already gone) and adopts the target.
        let closing = self.session_id;
        let next = self
            .sessions
            .iter()
            .filter(|(id, _)| *id != closing)
            .max_by_key(|(_, m)| m.updated_at)
            .map(|(id, _)| id)
            .unwrap_or_else(|| Self::mint_session(&self.data_root, &mut self.sessions));
        // The disk half (bin release + trash move + adopt-without-save)
        // is ordering the SHELL owns — see Effect::TrashSession.
        vec![Effect::TrashSession { closing, next }]
    }

    pub(in super::super) fn begin_rename_session(&mut self) -> Vec<Effect> {
        // Seed empty (the line has no selection, so a seeded label could
        // not be replaced by typing); the current label shows in the
        // switcher, and an empty commit clears back to it.
        self.open_rename_ask();
        vec![Effect::Redraw]
    }

    /// Enter on the rename Ask: the line is the new name. It is recorded in
    /// the shell's transcript as a command, as the address line did.
    pub(in crate::app) fn commit_rename_session(
        &mut self,
        ask: crate::ask::AskId,
        id: SessionId,
        name: String,
    ) -> Vec<Effect> {
        use crate::shell_services::{EntryPrivacy, ShellInput, ShellIntent, ShellOutcome};
        let target = self.fallback_shell_context();
        let entry = self.shell.record_omnibar(
            ShellInput::Omnibar(name.clone()),
            ShellIntent::Command {
                label: "Rename session".into(),
                action: crate::action::Action::RenameSession {
                    id,
                    name: name.clone(),
                },
            },
            target,
            EntryPrivacy::Ordinary,
        );
        self.asks.resolve(ask);
        let mut fx = self.update(crate::action::Action::RenameSession { id, name });
        self.shell.complete(
            entry,
            ShellOutcome::Completed {
                summary: "renamed session".into(),
            },
        );
        fx.push(Effect::Redraw);
        fx
    }

    pub(in super::super) fn rename_session(&mut self, id: SessionId, name: String) -> Vec<Effect> {
        let name = name.trim().to_string();
        let applied = self.sessions.update(id, |m| {
            m.display_name = (!name.is_empty()).then(|| name.clone());
        });
        if applied {
            let _ = self.sessions.flush_dirty();
            self.events
                .push(AppEvent::SessionRenamed(self.session_label(id)));
        }
        vec![Effect::Redraw]
    }

    pub(in super::super) fn empty_recycle_bin(&mut self) -> Vec<Effect> {
        // Athanor's oven, on command: the bin actor clears its store
        // and answers with the empty list (which refreshes the mirror).
        // A no-op when the bin is already empty (honest — no event).
        if self.removed.is_empty() {
            return vec![Effect::Redraw];
        }
        self.events
            .push(AppEvent::RecycleBinEmptied(self.removed.len()));
        vec![Effect::EmptyRecycleBin, Effect::Redraw]
    }

    /// Resolve the visible image misses the canvas observed in its last frame.
    /// Content-addressing makes duplicate references one request, and the
    /// canvas's byte-bounded LRU will ask again if an evicted digest later
    /// returns to view.
    pub(crate) fn resolve_pending_images(&mut self) -> usize {
        let refs = self.graph_runtimes.take_image_requests();
        if refs.is_empty() {
            return 0;
        }
        let sdir = self.session_dir();
        let mut loaded = 0;
        for image in refs {
            let Some(bytes) = session::load_image_blob(&sdir, &image.hex()) else {
                continue;
            };
            let Some(decoded) = crate::browse::decode_image_bytes(&bytes) else {
                continue;
            };
            self.graph_runtimes.register_resolved_image(
                image.digest,
                decoded.rgba,
                decoded.width,
                decoded.height,
            );
            loaded += 1;
        }
        loaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_snapshot_saves_the_inactive_leased_owner_and_rejects_a_stale_runtime() {
        let root = tempfile::tempdir().unwrap();
        let mut app = App::test_stub();
        app.data_root = root.path().to_owned();
        let active = app.graph_runtimes.active_graph();
        let graph = GraphId::from_uuid(Uuid::new_v4());
        let session = SessionId::new();
        let directory = session::session_dir(root.path(), session);
        let mut canvas = Canvas::new();
        let member = canvas.open_member_as_new_node(None, "https://example.test/inactive");
        app.graph_runtimes
            .activate_or_insert(graph, Some(session), canvas);
        app.graph_runtimes.activate(active);
        assert_eq!(app.graph_snapshot_save_effect(graph), None);
        app.graph_runtimes.get_mut(graph).unwrap().persistence =
            crate::session_persistence::SessionPersistence::writable(directory.clone(), None)
                .unwrap();
        let Some(Effect::SaveGraphSnapshot {
            graph,
            runtime,
            session,
        }) = app.graph_snapshot_save_effect(graph)
        else {
            panic!("inactive session should have its own save effect");
        };
        let path = directory.join(pandect::session_graph_store::GRAPH_FILE);
        assert!(
            app.persist_bound_graph_snapshot(graph, Uuid::new_v4(), session)
                .is_err()
        );
        assert!(!path.exists());
        app.persist_bound_graph_snapshot(graph, runtime, session)
            .unwrap();
        let reopened = crate::session_graph_file::load(&path).unwrap().unwrap();
        assert!(reopened.get_node_by_id(member).is_some());
        assert!(
            !app.session_dir()
                .join(pandect::session_graph_store::GRAPH_FILE)
                .exists()
        );
    }
}
