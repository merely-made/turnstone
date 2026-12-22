use std::path::PathBuf;

use uuid::Uuid;

use super::Shell;
use crate::kept_signature::{
    Choice, Command, ContextSet, Failure, Reply, Request, Target, choose_controller,
};
use crate::panes::PaneId;
use crate::trail_memory::{KeptDocumentRead, TrailCommand, memory_dir};

impl Shell {
    pub(in crate::shell) fn check_kept_signature(
        &mut self,
        pane: PaneId,
        target: Target,
        choice: Choice,
    ) {
        if !self
            .app
            .admits_neighborhood_validation(pane, &target.source)
            || !self
                .renderers
                .gloss
                .get(&pane)
                .is_some_and(|view| view.offers_signature(&target))
        {
            return;
        }
        let command = match choice {
            Choice::UseExpected => Ok(Command::Check {
                controller: None,
                contexts: None,
            }),
            Choice::ChooseController => {
                let Some(path) = choose_signature_input(
                    "Choose the expected signing controller",
                    "TURNSTONE_SCENARIO_PROOF_CONTROLLER_FILE",
                ) else {
                    return;
                };
                choose_controller(&path, None).map(|controller| Command::Check {
                    controller: Some(controller),
                    contexts: None,
                })
            },
            Choice::ChooseContexts => {
                let Some(path) = choose_signature_input(
                    "Choose an offline context set",
                    "TURNSTONE_SCENARIO_PROOF_CONTEXTS_FILE",
                ) else {
                    return;
                };
                ContextSet::local(&path).map(|contexts| Command::Check {
                    controller: None,
                    contexts: Some(contexts),
                })
            },
            Choice::Remember => {
                let Some(report) = self
                    .renderers
                    .gloss
                    .get(&pane)
                    .and_then(|view| view.signature_report(&target))
                else {
                    return;
                };
                if report.origin.is_none() {
                    return;
                }
                Ok(Command::Remember(report.evidence.clone()))
            },
        };
        self.submit_signature(pane, target, command);
    }

    fn submit_signature(&mut self, pane: PaneId, target: Target, command: Result<Command, String>) {
        let Some(attempt) = self.app.admit_structured_validation(&target.source) else {
            return;
        };
        let Some(stored) = attempt.stored.clone() else {
            return;
        };
        let generation = self.app.source_capture_generation;
        let request = Uuid::new_v4();
        let capture = attempt.request.clone();
        if !self
            .renderers
            .gloss
            .get_mut(&pane)
            .is_some_and(|view| view.begin_signature(&target, request))
        {
            return;
        }
        let failure = match command.and_then(|command| {
            let identity = self
                .app
                .personae_root()
                .ok_or("Unlock the profile to check this signature.")?;
            let directory = self
                .app
                .data_root
                .join("proof-checks")
                .join(eidetic::Hash::of(&identity).to_hex());
            Ok((command, directory))
        }) {
            Ok((command, directory)) => {
                let job = Request {
                    pane,
                    request,
                    target: target.clone(),
                    command,
                    directory,
                    read: KeptDocumentRead {
                        generation,
                        capture,
                        stored,
                        source: target.source.clone(),
                        directory: memory_dir(&self.app.session_dir()),
                    },
                };
                if self
                    .trail_handle
                    .command(TrailCommand::CheckKeptSignature(Box::new(job)))
                {
                    self.request_redraw();
                    return;
                }
                "The kept source store is unavailable.".into()
            },
            Err(error) => error,
        };
        self.accept_kept_signature(Reply {
            generation,
            pane,
            request,
            target,
            result: Err(Failure::Refused(failure)),
        });
    }

    pub(in crate::shell) fn accept_kept_signature(&mut self, mut reply: Reply) {
        #[cfg(feature = "authoring")]
        if self.app.source_capture_generation == reply.generation
            && let Ok(report) = &reply.result
            && let Some(receipt) = &report.receipt
            && let Err(error) = self.app.document_versions.signature_checked(receipt)
        {
            tracing::warn!(%error, "signature check not kept for citing documents");
        }
        if self.app.source_capture_generation != reply.generation
            || !self
                .app
                .admits_neighborhood_validation(reply.pane, &reply.target.source)
            || !self
                .renderers
                .gloss
                .get(&reply.pane)
                .is_some_and(|view| view.awaits_signature(&reply))
        {
            return;
        }
        if let Err(Failure::ControllerNeeded(contexts)) = &mut reply.result {
            if let Some(path) = choose_signature_input(
                "Choose the expected signing controller",
                "TURNSTONE_SCENARIO_PROOF_CONTROLLER_FILE",
            ) {
                let command = choose_controller(&path, None).map(|controller| Command::Check {
                    controller: Some(controller),
                    contexts: contexts.take(),
                });
                self.submit_signature(reply.pane, reply.target, command);
                return;
            }
            reply.result = Err(Failure::Refused(
                "Choose an expected signing controller to check this signature.".into(),
            ));
        }
        if let Some(view) = self.renderers.gloss.get_mut(&reply.pane) {
            view.finish_signature(reply);
            self.request_redraw();
        }
    }
}

fn choose_signature_input(title: &str, scenario: &str) -> Option<PathBuf> {
    std::env::var_os("TURNSTONE_SCENARIO")
        .and_then(|_| std::env::var_os(scenario))
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            rfd::FileDialog::new()
                .set_title(title)
                .add_filter("JSON documents", &["json", "jsonld"])
                .pick_file()
        })
}
