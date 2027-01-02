use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use armillary::{ActorHandle, Emitter, Wake, spawn_named};

use super::reader::{DigestCache, DigestRequest, build_model};
use crate::action::Update;
use crate::panes::SessionId;
use crate::reading_view::ReadingState;
use crate::session::session_dir;

pub(crate) enum HistoryWorkerCommand {
    Refresh(Box<DigestRequest>),
    MarkForeignDone {
        data_root: PathBuf,
        session: SessionId,
        url: String,
        follow_up: Option<Box<DigestRequest>>,
    },
}

pub(crate) fn spawn_history_worker(
    wake: Wake,
) -> (ActorHandle<HistoryWorkerCommand>, Receiver<Update>) {
    spawn_named(
        "history-page",
        wake,
        move |commands, out: Emitter<Update>| {
            let mut cache = DigestCache::default();
            let mut next_cmd: Option<HistoryWorkerCommand> = None;
            loop {
                let command = match next_cmd.take() {
                    Some(cmd) => cmd,
                    None => match commands.recv() {
                        Ok(cmd) => cmd,
                        Err(_) => break,
                    },
                };
                match command {
                    HistoryWorkerCommand::Refresh(mut request) => {
                        while let Ok(queued) = commands.try_recv() {
                            match queued {
                                HistoryWorkerCommand::Refresh(newer) => request = newer,
                                other => {
                                    next_cmd = Some(other);
                                    break;
                                },
                            }
                        }
                        let model = build_model(&mut cache, &request);
                        out.emit(Update::HistoryPageReady {
                            generation: request.generation,
                            user_initiated: request.user_initiated,
                            model: Box::new(model),
                        });
                    },
                    HistoryWorkerCommand::MarkForeignDone {
                        data_root,
                        session,
                        url,
                        follow_up,
                    } => {
                        let dir = session_dir(&data_root, session);
                        let mut state = ReadingState::load_with_limits(&dir, Default::default());
                        if state.load_error.is_none() && state.mark_done(&url) {
                            if let Err(error) = state.save(&dir) {
                                tracing::warn!(%error, "a page marked done in another session was not saved");
                            }
                        }
                        if let Some(request) = follow_up {
                            let model = build_model(&mut cache, &request);
                            out.emit(Update::HistoryPageReady {
                                generation: request.generation,
                                user_initiated: true,
                                model: Box::new(model),
                            });
                        }
                    },
                }
            }
        },
    )
}
