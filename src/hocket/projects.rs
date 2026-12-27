//! Resolve native choices off the graph thread. Recheck the ticket before
//! dispatching file work as well as when returning its result.
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use armillary::{ActorHandle, Wake};
use hocket_app::{Reply, Request, Update, surface_api::Host};
use hocket_engine::EngineAudio;
use hocket_host::{
    connections::Connections,
    dialogs::Dialog,
    project_io::{ProjectReply, ProjectRequest, spawn_project_worker},
    shared::worker::{JoinedWorker, chosen_copy_name},
};

pub(super) struct Projects {
    dialogs: ActorHandle<Request>,
    choices: Receiver<Result<ProjectRequest, Reply>>,
    worker: JoinedWorker<ProjectRequest>,
    replies: Receiver<ProjectReply>,
}

impl Projects {
    pub(super) fn new(wake: Wake) -> Self {
        Self::with_picker(wake, choose)
    }

    fn with_picker(
        wake: Wake,
        mut pick: impl FnMut(Dialog) -> Option<PathBuf> + Send + 'static,
    ) -> Self {
        let (dialogs, choices) = armillary::spawn(wake.clone(), move |requests, replies| {
            let files = Connections::default();
            while let Ok(Request { ticket, command }) = requests.recv() {
                let choice = match files.job(command, "Hocket".into(), &mut pick) {
                    Ok(Some(command)) => Ok(ProjectRequest { ticket, command }),
                    Ok(None) => Err(ticket.reply(Update::Cancelled)),
                    Err(reason) => Err(ticket.reply(Update::Failed(reason))),
                };
                replies.emit(choice);
            }
        });
        let (worker, replies) = spawn_project_worker(
            wake,
            Box::new(|_| Err("Turnstone uses Hocket project files".into())),
        );
        Self {
            dialogs,
            choices,
            worker: JoinedWorker::new(worker),
            replies,
        }
    }

    pub(super) fn submit(&self, host: &Host<EngineAudio>, request: Request) {
        let ticket = request.ticket;
        if !self.dialogs.command(request) {
            host.apply(ticket.reply(Update::Failed("Hocket file chooser stopped".into())));
        }
    }

    pub(super) fn poll(&mut self, host: &Host<EngineAudio>) {
        for choice in self.choices.try_iter() {
            match choice {
                Ok(request) => {
                    let ticket = request.ticket;
                    if host.awaiting(ticket) && !self.worker.command(request) {
                        host.apply(
                            ticket.reply(Update::Failed("Hocket project worker stopped".into())),
                        );
                    }
                },
                Err(reply) => {
                    host.apply(reply);
                },
            }
        }
        for ProjectReply { ticket, update } in self.replies.try_iter() {
            if host.awaiting(ticket) {
                host.apply(ticket.reply(Connections::default().update(update)));
            }
        }
    }
}

fn choose(dialog: Dialog) -> Option<PathBuf> {
    let picker = rfd::FileDialog::new();
    let (mut path, extension) = match dialog {
        Dialog::Open => return picker.add_filter("Hocket project", &["hock"]).pick_file(),
        Dialog::Save(label) => (
            picker
                .add_filter("Hocket project", &["hock"])
                .set_file_name(chosen_copy_name(&label).to_string_lossy())
                .save_file()?,
            "hock",
        ),
        Dialog::Mix(name) => (
            picker
                .add_filter("WAV audio", &["wav"])
                .set_file_name(name)
                .save_file()?,
            "wav",
        ),
        Dialog::Kit => {
            return picker
                .set_title("Choose an audio pack folder")
                .pick_folder();
        },
        Dialog::Midi => {
            return picker
                .set_title("Export rhythm MIDI to a new file")
                .pick_folder();
        },
        Dialog::Send(_) | Dialog::Receive => return None,
    };
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hocket_app::{HocketApp, RecorderMount, Services, surface_api::Handle};
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    #[test]
    fn closing_a_recorder_during_a_file_choice_never_writes_the_stale_copy() {
        let graph = crate::audio::OutputGraph::offline().open().unwrap();
        let mut app = HocketApp::new(RecorderMount::new(7), Services::files());
        app.choose_project_to_save();
        let handle = Handle::new(app, EngineAudio::borrowed(&graph));
        let host = handle.host();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.hock");
        let (answer, choices) = mpsc::channel();
        let (started, dialog) = mpsc::channel();
        let (wake, ready) = mpsc::channel();
        let mut jobs = Projects::with_picker(
            Arc::new(move || {
                let _ = wake.send(());
            }),
            move |dialog| {
                assert!(matches!(dialog, Dialog::Save(_)));
                started.send(()).unwrap();
                choices.recv_timeout(Duration::from_secs(5)).unwrap()
            },
        );
        let request = host.drain_requests().pop().unwrap();
        jobs.submit(&host, request);
        dialog.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(!host.request_close());
        graph.service().unwrap();
        graph.render(&[], &mut [0.; 512]).unwrap();
        drop(handle);
        answer.send(Some(path.clone())).unwrap();
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        jobs.poll(&host);
        drop(jobs);
        assert!(!path.exists());
    }

    #[test]
    fn the_native_worker_saves_and_reopens_a_loop_in_a_new_recorder() {
        let graph = crate::audio::OutputGraph::offline().open().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("loop.hock");
        for save in [true, false] {
            let mut app = HocketApp::new(RecorderMount::new(7), Services::files());
            if save {
                let track = app.recorder.session.tracks[0].id;
                app.recorder
                    .append_imported_audio(track, &[0.125; 4096], 48_000, 1)
                    .unwrap();
                app.choose_project_to_save();
            } else {
                app.choose_project_to_open();
            }
            let handle = Handle::new(app, EngineAudio::borrowed(&graph));
            let host = handle.host();
            let dest = path.clone();
            let mut jobs = Projects::with_picker(Arc::new(|| {}), move |_| Some(dest.clone()));
            let request = host.drain_requests().pop().unwrap();
            let ticket = request.ticket;
            jobs.submit(&host, request);
            let until = Instant::now() + Duration::from_secs(5);
            while host.awaiting(ticket) {
                jobs.poll(&host);
                assert!(Instant::now() < until);
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(path.is_file());
            assert!(host.service_audio(|_, recorder| {
                assert_eq!(recorder.session.tracks[0].layers.len(), 1);
            }));
            assert!(host.request_close());
        }
    }
}
