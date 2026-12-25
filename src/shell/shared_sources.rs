use super::Shell;
use crate::action::Update;
use crate::shared_sessions::{Command, Outstanding};
use crate::source_capture::CapturePhase;
use crate::trail_memory::TrailCommand;
use crate::trail_memory::shared_source::{Answer, Arrival, Ask, Reply, Request};
use pandect::SessionId;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct SharedSources {
    generation: uuid::Uuid,
    looking: bool,
    packing: Option<String>,
    to_pack: VecDeque<Arrival>,
}

impl Shell {
    fn ask_for_source(&self, ask: Ask) -> bool {
        let session = self.app.session_id;
        let folder = crate::session::session_dir(&self.app.data_root, session);
        let request = Request {
            session,
            generation: self.app.source_capture_generation,
            directory: crate::trail_memory::memory_dir(&folder),
            ask,
        };
        let request = TrailCommand::SharedSource(Box::new(request));
        self.trail_handle.command(request)
    }

    fn tell_sender(&self, command: Command) {
        if let Some(sender) = &self.shared_sessions {
            sender.commands.command(command);
        }
    }

    pub(super) fn sources_outstanding(&mut self, outstanding: Outstanding) {
        let Outstanding {
            session,
            unshared,
            shared,
        } = outstanding;
        if session != self.app.session_id
            || self.app.session_load_refused()
            || !self.app.research.is_available()
        {
            return;
        }
        let generation = self.app.source_capture_generation;
        if self.shared_sources.generation != generation {
            self.shared_sources = SharedSources {
                generation,
                ..Default::default()
            };
        }
        for annotation in unshared {
            let sources = &mut self.shared_sources;
            let mut asked = sources.to_pack.iter();
            if sources.packing.as_ref() == Some(&annotation)
                || asked.any(|(_, stored)| stored.annotation_manifest == annotation)
            {
                continue;
            }
            let saved = self.app.source_captures.values().find_map(|attempt| {
                let stored = attempt.stored.as_ref()?;
                let saved = attempt.phase == CapturePhase::Saved
                    && attempt.request.session == session
                    && stored.annotation_manifest == annotation;
                saved.then(|| (attempt.request.clone(), stored.clone()))
            });
            sources.to_pack.extend(saved);
        }
        if !shared.is_empty() && !self.shared_sources.looking {
            self.shared_sources.looking = self.ask_for_source(Ask::Held(shared));
        }
        self.pack_next_source();
    }

    fn pack_next_source(&mut self) {
        if self.shared_sources.packing.is_some() {
            return;
        }
        if let Some((request, stored)) = self.shared_sources.to_pack.pop_front() {
            let annotation = stored.annotation_manifest.clone();
            if self.ask_for_source(Ask::Pack(request, stored)) {
                self.shared_sources.packing = Some(annotation);
            }
        }
    }

    pub(super) fn keep_fetched_source(
        &mut self,
        session: SessionId,
        annotation: String,
        packed: Vec<u8>,
    ) {
        if session != self.app.session_id || !self.app.research.is_available() {
            return;
        }
        let mut pages: Vec<_> = self
            .app
            .saved_source_admissions()
            .into_iter()
            .filter(|page| page.error.is_none() && page.key.annotation_manifest == annotation)
            .map(|page| (page.key.graph, page.key.node))
            .collect();
        pages.dedup();
        if !pages.is_empty() {
            self.ask_for_source(Ask::Keep {
                annotation,
                packed,
                pages,
            });
        }
    }

    pub(super) fn shared_source_answered(&mut self, reply: Reply) {
        let Reply {
            session,
            generation,
            answer,
        } = reply;
        if session != self.app.session_id || generation != self.app.source_capture_generation {
            return;
        }
        match answer {
            Answer::Held(asked, held) => {
                self.shared_sources.looking = false;
                match held {
                    Ok(held) => {
                        for annotation in asked {
                            self.tell_sender(match held.contains(&annotation) {
                                true => Command::SettleSource(session, annotation),
                                false => Command::FetchSource(session, annotation),
                            });
                        }
                    },
                    Err(reason) => tracing::debug!(%reason, "saved sources wait to be compared"),
                }
            },
            Answer::Packed(annotation, packed) => {
                self.shared_sources.packing = None;
                match packed {
                    Ok(packed) => self.tell_sender(Command::KeepSource {
                        local: session,
                        annotation,
                        packed,
                        now_ms: crate::denizen::now_ms(),
                    }),
                    Err(reason) => self.source_refused(session, annotation, reason),
                }
                self.pack_next_source();
            },
            Answer::Kept(annotation, kept) => match kept {
                Ok(arrived) => {
                    self.tell_sender(Command::SettleSource(session, annotation));
                    for (request, stored) in arrived {
                        let effects = self.app.apply_update(Update::SourceCaptureRevalidated {
                            capture_generation: generation,
                            request,
                            stored,
                        });
                        self.run_effects(effects);
                    }
                },
                Err(reason) => self.source_refused(session, annotation, reason),
            },
        }
    }

    fn source_refused(&mut self, session: SessionId, annotation: String, reason: String) {
        if !self.app.research.is_available() {
            return;
        }
        tracing::warn!(%reason, "a saved source is not shared");
        self.app.note(crate::observe::AppEvent::InteractionMissed {
            what: "share-source",
            target: reason,
        });
        self.tell_sender(Command::SettleSource(session, annotation));
    }
}
