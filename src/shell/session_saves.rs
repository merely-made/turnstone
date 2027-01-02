use super::*;
use crate::panes::{GraphId, SessionId};
use crate::session_save::SessionSave;
use kernel::graph::Graph;
use armillary::{ActorHandle, Emitter, Wake, spawn_named};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Save {
    Session,
    Scene(GraphId),
    Snapshot {
        graph: GraphId,
        runtime: uuid::Uuid,
        session: SessionId,
    },
}

type Written = io::Result<Vec<String>>;

struct Finished {
    save: Save,
    graph: Option<Arc<Graph>>,
    directory: PathBuf,
    took: Duration,
    written: Written,
}

#[derive(Default)]
pub(super) struct SessionSaves {
    worker: Option<(ActorHandle<SessionSave>, Receiver<(Duration, Written)>)>,
    running: Option<(Save, PathBuf, Option<Arc<Graph>>)>,
    waiting: VecDeque<Save>,
    rests_until: Option<Instant>,
}

fn write_each(saves: Receiver<SessionSave>, out: Emitter<(Duration, Written)>) {
    while let Ok(save) = saves.recv() {
        let started = Instant::now();
        let written = save.write();
        out.emit((started.elapsed(), written));
    }
}

impl SessionSaves {
    pub(super) fn want(&mut self, save: Save) {
        if !self.waiting.contains(&save) {
            self.waiting.push_back(save);
        }
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        self.rests_until
            .filter(|_| self.running.is_none() && !self.waiting.is_empty())
    }

    fn rest(&mut self, until: Instant) {
        self.rests_until = Some(until);
    }

    fn next(&mut self, now: Instant) -> Option<Save> {
        if self.running.is_some() || self.rests_until.is_some_and(|until| now < until) {
            return None;
        }
        self.waiting.pop_front()
    }

    fn start(&mut self, save: Save, job: SessionSave, wake: Wake) {
        self.running = Some((save, job.directory().to_path_buf(), job.written_graph()));
        self.worker
            .get_or_insert_with(|| spawn_named("session-save", wake, write_each))
            .0
            .command(job);
    }

    fn take(&mut self) -> Option<Finished> {
        self.running.as_ref()?;
        match self.worker.as_ref()?.1.try_recv() {
            Ok(report) => self.finish(Some(report)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => self.finish(None),
        }
    }

    fn wait(&mut self) -> Option<Finished> {
        self.running.as_ref()?;
        let report = self.worker.as_ref()?.1.recv().ok();
        self.finish(report)
    }

    fn finish(&mut self, report: Option<(Duration, Written)>) -> Option<Finished> {
        let (save, directory, graph) = self.running.take()?;
        let (took, written) = report.unwrap_or_else(|| {
            self.worker = None;
            let stopped = io::Error::other("the save thread stopped");
            (Duration::ZERO, Err(stopped))
        });
        Some(Finished {
            save,
            graph,
            directory,
            took,
            written,
        })
    }
}

impl Shell {
    pub(super) fn save_ready_graph_scene(&mut self, pane: crate::panes::PaneId) {
        let Some(graph) = self.app.graph_for_pane(pane) else {
            return;
        };
        if self
            .app
            .graph_runtimes
            .get(graph)
            .is_some_and(|runtime| runtime.scene_save_pending && runtime.scene_at_rest())
        {
            self.session_saves.want(Save::Scene(graph));
        }
    }

    pub(super) fn save_graph_folds(&mut self, graph: GraphId) {
        let kept = self
            .app
            .graph_runtimes
            .get(graph)
            .is_some_and(|runtime| runtime.session.is_some());
        if kept && let Err(error) = self.app.save_scene_view(graph) {
            tracing::warn!(%error, "fold view persistence refused or failed");
        }
    }

    pub(super) fn pump_session_saves(&mut self) {
        if let Some(finished) = self.session_saves.take() {
            self.session_save_finished(finished);
        }
        while let Some(save) = self.session_saves.next(Instant::now()) {
            self.start_session_save(save, false);
        }
    }

    pub(super) fn save_settled_reading(&mut self, now: Instant) -> Option<Instant> {
        if self.app.reading.save_timer.due(now) {
            self.app.save_waiting_reading();
        }
        self.app.reading.save_timer.deadline()
    }

    pub(super) fn finish_session_saves(&mut self) {
        self.app.save_waiting_reading();
        loop {
            if let Some(finished) = self.session_saves.wait() {
                self.session_save_finished(finished);
            }
            let Some(save) = self.session_saves.waiting.pop_front() else {
                return;
            };
            self.start_session_save(save, true);
        }
    }

    fn start_session_save(&mut self, save: Save, at_once: bool) {
        let prepared = match save {
            Save::Session => self.prepare_session_save(),
            Save::Scene(graph) => self.app.prepare_scene_save(graph, at_once),
            Save::Snapshot {
                graph,
                runtime,
                session,
            } => self
                .app
                .prepare_graph_snapshot(graph, runtime, session)
                .map(Some),
        };
        match prepared {
            Ok(Some(job)) => {
                self.stage_part_attachments(save, job.written_graph().as_deref());
                self.session_saves.start(save, job, self.fetch_wake.clone())
            },
            Ok(None) => self.stage_part_attachments(save, None),
            Err(error) => {
                self.stage_part_attachments(save, None);
                self.session_save_failed(save, &error)
            },
        }
    }

    fn prepare_session_save(&mut self) -> io::Result<Option<SessionSave>> {
        if !self.stations_can_be_saved() {
            return Ok(None);
        }
        let active = self.app.graph_runtimes.active_graph();
        for graph in self.app.graph_runtimes.pending_scene_graphs() {
            if graph != active {
                self.session_saves.want(Save::Scene(graph));
            }
        }
        self.app.prepare_session_save().map(Some)
    }

    fn stations_can_be_saved(&mut self) -> bool {
        let Err(reason) = self.app.prepare_shared_stations_for_save() else {
            return true;
        };
        tracing::warn!(%reason, "pane station persistence refused; session save skipped");
        self.app.note(crate::observe::AppEvent::InteractionMissed {
            what: "save-pane-stations",
            target: reason,
        });
        false
    }

    fn session_save_finished(&mut self, finished: Finished) {
        let Finished {
            save,
            graph,
            directory,
            took,
            written,
        } = finished;
        self.finish_part_attachments(written.is_ok());
        let rest = self.app.project.saving().rest_after(took);
        self.session_saves.rest(Instant::now() + rest);
        let ended = written.and_then(|unused| match save {
            Save::Session => {
                self.save_session_layouts(&directory, &unused);
                if directory == self.app.session_dir()
                    && let Some(graph) = graph
                {
                    self.send_saved_session(self.app.session_id, graph);
                }
                Ok(())
            },
            Save::Scene(graph) => self.app.save_scene_view(graph),
            Save::Snapshot { .. } => Ok(()),
        });
        if let Err(error) = ended {
            self.session_save_failed(save, &error);
        }
    }

    fn session_save_failed(&mut self, save: Save, error: &io::Error) {
        tracing::warn!(%error, ?save, "a session file could not be saved");
        let what = match save {
            Save::Session => return,
            Save::Scene(_) => "graph-scene-save",
            Save::Snapshot { .. } => "save-graph-snapshot",
        };
        self.app.note(crate::observe::AppEvent::InteractionMissed {
            what,
            target: error.to_string(),
        });
    }

    fn save_session_layouts(&mut self, directory: &Path, unused_images: &[String]) {
        if directory != self.app.session_dir() || !self.stations_can_be_saved() {
            return;
        }
        if let Some(binding) = self.app.place.binding() {
            match session::update_place_binding(directory, binding) {
                Ok(true) => {},
                Ok(false) => tracing::warn!(
                    "place state carries a binding with no admitted place.json; \
                     refusing to create one outside admission"
                ),
                Err(error) => tracing::warn!(%error, "failed to persist place binding"),
            }
        }
        let dropped =
            session::drop_images(directory, unused_images, self.app.graph_runtimes.graph());
        if dropped > 0 {
            tracing::info!(dropped, "removed session images that no page uses");
        }
        if let Err(error) = crate::panes::store::save_primary(
            directory,
            &self.app.frisket,
            self.app.active_pane,
            Some(self.app.next_pane_id),
            self.app.primary_publisher(),
        ) {
            tracing::warn!(%error, "failed to persist the pane layout");
        }
        if self.app.reading.workbench_error.is_none()
            && let Some(workbench) = self.app.workbench_for_pane(self.app.default_graph_pane())
            && let Err(reason) =
                session::save_workbench(directory, workbench, self.app.project.forme_limits())
        {
            self.app.refuse_workbench(reason);
        }
        session::save_lens_spaces(directory, &self.app.lenses);
        if let Err(error) = self.app.gemini_identities.save(&self.app.data_root) {
            tracing::warn!(%error, "failed to persist Gemini identity bindings");
        }
        if let Some(score) = self.app.graph_runtimes.projection_score() {
            session::save_projection_score(directory, score);
        }
        self.save_graph_folds(self.app.graph_runtimes.active_graph());
        self.app.touch_session_manifest();
    }
}

#[cfg(test)]
#[path = "session_saves_tests.rs"]
mod tests;
