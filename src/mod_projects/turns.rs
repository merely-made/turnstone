// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Turns, off the window's thread: a turn may stand still for the network. While one
//! runs its script is out of the project and the list stays unlocked, so the window
//! and the other mods go on. A turn on a page runs over the mod's copy there; the
//! shell then lends the page for the replay ([`TurnEnd::Replay`]).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use document_host::{DocumentScript, PageTurn, TurnOutcome};
use inker::session_engine::DocumentSession;
use netrender::Scene;

use super::page::{LivePage, PageAttach, PageBinding};
use super::{ModProjectHost, Project, doc};

/// How a turn left the worker.
#[derive(Debug)]
pub enum TurnEnd {
    Done { id: String, result: Result<String, String> },
    /// A page mod's turn is ready for [`ModProjectHost::replay_page_turn`].
    Replay { id: String },
}

/// Told of each [`TurnEnd`], on the worker's thread.
pub type OnTurn = Box<dyn Fn(TurnEnd) + Send + Sync>;

/// What a project keeps while its script is out on a turn.
pub(super) struct Running {
    ticket: u64,
    kind: String,
    page: Option<PageBinding>,
    revision: u64,
    outline: Vec<String>,
}

enum Script {
    Document(DocumentScript),
    Page(PageAttach),
}

/// A turn to run: the script and the event.
struct Job {
    id: String,
    ticket: u64,
    kind: String,
    payload: String,
    script: Script,
}

/// A turn that ran, or trapped.
struct Ran {
    id: String,
    ticket: u64,
    kind: String,
    script: Script,
    /// `None` is a page's turn, waiting in its `pending`.
    outcome: Result<Option<TurnOutcome>, String>,
}

impl Job {
    fn run(self) -> Ran {
        let Self { id, ticket, kind, payload, mut script } = self;
        let outcome = match &mut script {
            Script::Document(script) => script.deliver_event(&kind, &payload).map(Some),
            Script::Page(page) => page.script.run_turn(&kind, &payload).map(|turn| {
                page.pending = Some((kind.clone(), turn));
                None
            }),
        };
        Ran { id, ticket, kind, script, outcome: outcome.map_err(|e| format!("{e:#}")) }
    }
}

impl Script {
    fn let_go(self) {
        let _ = match self {
            Self::Document(script) => script.detach().map(drop),
            Self::Page(page) => page.script.detach(),
        };
    }
}

impl Project {
    pub(super) fn attached(&self) -> bool {
        self.script.is_some() || self.page.is_some() || self.running.is_some()
    }

    /// Refuse a step that would swap the script out from under its turn.
    pub(super) fn settled(&self) -> Result<(), String> {
        match &self.running {
            Some(run) => Err(format!(
                "{} is still running turn '{}'; wait for it or detach",
                self.manifest.mod_id, run.kind
            )),
            None => Ok(()),
        }
    }

    pub(super) fn bound_to(&self) -> Option<PageBinding> {
        let running = self.running.as_ref().and_then(|run| run.page);
        self.page.as_ref().map(|page| page.binding).or(running)
    }

    /// The row's status and the document's outline.
    pub(super) fn attachment_words(&self) -> (String, Vec<String>) {
        if let Some(run) = &self.running {
            let to = if run.page.is_some() { " to a page" } else { "" };
            let status =
                format!("Attached{to}, revision {}, running turn {}", run.revision, run.kind);
            (status, run.outline.clone())
        } else if let Some(page) = &self.page {
            let status = format!("Attached to a page, revision {}", page.script.revision());
            (status, ModProjectHost::page_outline(page))
        } else if let Some(script) = &self.script {
            let status = format!("Attached, revision {}", script.revision());
            (status, doc::outline(script.dom()))
        } else if let Some(why) = &self.detached {
            (format!("Not attached ({why})"), Vec::new())
        } else {
            ("Not attached".into(), Vec::new())
        }
    }

    /// Take the script off the project, ending its fetches. A turn under way keeps the
    /// script until it ends, and then finds it is no longer wanted.
    pub(super) fn release(&mut self) -> bool {
        self.gate = None;
        let attached = self.attached();
        self.running = None;
        if let Some(page) = self.page.take() {
            // The page keeps what the last applied turn made it (D14).
            Script::Page(page).let_go();
        }
        if let Some(script) = self.script.take() {
            Script::Document(script).let_go();
        }
        attached
    }

    /// A trapped turn: the script is gone (D20).
    fn trapped(&mut self, id: &str, kind: &str, error: &str) -> String {
        let why = format!("turn '{kind}' trapped: {error}");
        self.last_trap = Some(why.clone());
        self.last_turn = Some(format!("turn {kind}: trapped, detached"));
        self.gate = None;
        format!("{id}: {why}")
    }
}

impl ModProjectHost {
    /// Who hears of each ended turn; the first call counts.
    pub fn on_turn(&self, told: OnTurn) {
        let _ = self.on_turn.set(told);
    }

    /// Deliver one event to the attached script on a worker thread. `Ok` is the turn
    /// begun; [`on_turn`](Self::on_turn) and the row tell how it ended. A trap detaches
    /// the script and is the project's last trap.
    pub fn turn(self: &Arc<Self>, id: &str, kind: &str, payload: &str) -> Result<(), String> {
        let job = self.begin(id, kind, payload)?;
        let host = self.clone();
        let worker = move || {
            if let Some(end) = host.settle(job.run()) {
                if let Some(told) = host.on_turn.get() {
                    told(end);
                }
            }
        };
        std::thread::Builder::new().name("mod-turn".into()).spawn(worker).map(drop).map_err(|e| {
            let why = format!("the turn's thread could not start: {e}");
            let _ = self.with(id, |p, _| {
                p.release();
                p.detached = Some(why.clone());
                Ok(())
            });
            format!("{id}: {why}")
        })
    }

    fn begin(&self, id: &str, kind: &str, payload: &str) -> Result<Job, String> {
        self.with(id, |p, _| {
            p.settled()?;
            let (_, outline) = p.attachment_words();
            let (script, page, revision) = if let Some(page) = p.page.take() {
                let (binding, revision) = (page.binding, page.script.revision());
                (Script::Page(page), Some(binding), revision)
            } else if let Some(script) = p.script.take() {
                let revision = script.revision();
                (Script::Document(script), None, revision)
            } else {
                return Err(format!("{id} is not attached"));
            };
            let ticket = self.tickets.fetch_add(1, Ordering::Relaxed);
            p.running = Some(Running { ticket, kind: kind.into(), page, revision, outline });
            Ok(Job { id: id.into(), ticket, kind: kind.into(), payload: payload.into(), script })
        })
    }

    /// Put a turn's script back. `None` when the project let go of it meanwhile.
    fn settle(&self, ran: Ran) -> Option<TurnEnd> {
        let Ran { id, ticket, kind, script, outcome } = ran;
        let mut unwanted = None;
        let end = self
            .with(&id, |p, _| {
                if p.running.as_ref().is_none_or(|run| run.ticket != ticket) {
                    unwanted = Some(script);
                    return Ok(None);
                }
                let outcome = match outcome {
                    Ok(outcome) => outcome,
                    Err(error) => {
                        let on_page = p.running.take().is_some_and(|run| run.page.is_some());
                        let line = p.trapped(&id, &kind, &error);
                        if on_page {
                            p.detached = p.last_trap.clone();
                        }
                        return Ok(Some(TurnEnd::Done { id: id.clone(), result: Err(line) }));
                    },
                };
                match script {
                    Script::Document(script) => {
                        p.running = None;
                        p.keep_logs(script.guest_logs());
                        p.script = Some(script);
                    },
                    // Still running until the replay.
                    Script::Page(page) => p.page = Some(page),
                }
                Ok(Some(match outcome {
                    Some(outcome) => {
                        let line = format!("turn {kind}: {}", outcome_words(&outcome));
                        p.last_turn = Some(line.clone());
                        TurnEnd::Done { id: id.clone(), result: Ok(line) }
                    },
                    None => TurnEnd::Replay { id: id.clone() },
                }))
            })
            .ok()
            .flatten();
        if let Some(script) = unwanted {
            script.let_go();
        }
        end
    }

    /// Apply the turn a page mod has ready to the lent page. The line ends with the
    /// engine's restyled count for the turn. `None` when no turn is waiting: the mod
    /// was detached since.
    pub fn replay_page_turn(
        &self,
        id: &str,
        session: &mut dyn DocumentSession<Scene>,
    ) -> Option<String> {
        let line = self.with(id, |p, _| {
            let Some(attach) = p.page.as_mut() else { return Ok(None) };
            let Some((kind, turn)): Option<(String, PageTurn)> = attach.pending.take() else {
                return Ok(None);
            };
            p.running = None;
            let mut page = LivePage { session, restyled: 0 };
            let outcome = attach.script.replay(turn, &mut page);
            let line =
                format!("turn {kind}: {}, page restyled {}", outcome_words(&outcome), page.restyled);
            let logs = attach.script.guest_logs().to_vec();
            p.keep_logs(&logs);
            p.last_turn = Some(if matches!(outcome, TurnOutcome::PageMoved) {
                format!("turn {kind}: refused, the page moved")
            } else {
                line.clone()
            });
            Ok(Some(line))
        });
        line.ok().flatten()
    }

    /// [`turn`](Self::turn) to its end on this thread.
    #[cfg(test)]
    pub(crate) fn turn_blocking(&self, id: &str, kind: &str, payload: &str) -> Result<String, String> {
        match self.settle(self.begin(id, kind, payload)?.run()) {
            Some(TurnEnd::Done { result, .. }) => result,
            other => Err(format!("{id}: {other:?}")),
        }
    }

    /// A page turn and its replay on this thread.
    #[cfg(test)]
    pub(crate) fn turn_page_blocking(
        &self,
        id: &str,
        kind: &str,
        payload: &str,
        session: &mut dyn DocumentSession<Scene>,
    ) -> Result<String, String> {
        match self.settle(self.begin(id, kind, payload)?.run()) {
            Some(TurnEnd::Replay { .. }) => {
                self.replay_page_turn(id, session).ok_or_else(|| "nothing to replay".into())
            },
            Some(TurnEnd::Done { result, .. }) => result,
            None => Err(format!("{id} was detached")),
        }
    }
}

fn outcome_words(outcome: &TurnOutcome) -> String {
    match outcome {
        TurnOutcome::Applied(rev) => format!("applied, rev {rev}"),
        TurnOutcome::Conflict(rev) => format!("conflict, current rev {rev}"),
        TurnOutcome::UnknownNode(id) => format!("unknown node {id}"),
        TurnOutcome::Refused(why) => format!("refused ({why})"),
        TurnOutcome::PageMoved => "page moved".to_string(),
    }
}
