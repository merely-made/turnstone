use super::{Exchange, Folders, Found, Outgoing, SharedCopies, exchange, reconcile};
use armillary::{ActorHandle, Emitter, Wake, spawn_named};
use browsing::Side;
use domain_store::{Seen, SessionDomain};
use pandect::SessionId;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

pub(crate) const LOOK_EVERY: Duration = Duration::from_secs(3);

pub(crate) enum Command {
    Send(Outgoing),
    Choose(SessionId, Side),
    Look,
}

pub(crate) enum Report {
    Exchanged(SessionId, Exchange),
    Found(Vec<Found>),
    Waiting(String),
}

pub(crate) type Open = Box<dyn FnMut() -> Result<Box<dyn SessionDomain>, String> + Send>;

pub(crate) struct Sender {
    pub(crate) commands: ActorHandle<Command>,
    pub(crate) reports: Receiver<Report>,
}

struct Work {
    open: Open,
    domain: Option<Box<dyn SessionDomain>>,
    copies: SharedCopies,
    folders: Folders,
    latest: Option<Outgoing>,
    choice: Option<Side>,
    seen: Option<Seen>,
    fresh: bool,
    problem: Option<String>,
}

impl Sender {
    pub(crate) fn start(data_root: &Path, open: Open, every: Duration, wake: Wake) -> Self {
        let work = Work {
            open,
            domain: None,
            copies: SharedCopies::under(data_root),
            folders: Folders {
                sessions: crate::session::sessions_root(data_root),
            },
            latest: None,
            choice: None,
            seen: None,
            fresh: true,
            problem: None,
        };
        let (commands, reports) = spawn_named("shared-sessions", wake, move |asks, out| {
            work.run(asks, every, out)
        });
        Self { commands, reports }
    }
}

impl Work {
    fn run(mut self, asks: Receiver<Command>, every: Duration, out: Emitter<Report>) {
        loop {
            match asks.recv_timeout(every) {
                Ok(ask) => {
                    self.take(ask);
                    asks.try_iter().for_each(|ask| self.take(ask));
                },
                Err(RecvTimeoutError::Timeout) => {},
                Err(RecvTimeoutError::Disconnected) => return,
            }
            match self.turn(&out) {
                Ok(()) => self.problem = None,
                Err(reason) => {
                    self.fresh = true;
                    if self.problem.as_ref() != Some(&reason) {
                        out.emit(Report::Waiting(reason.clone()));
                        self.problem = Some(reason);
                    }
                },
            }
        }
    }

    fn take(&mut self, ask: Command) {
        self.fresh = true;
        match ask {
            Command::Send(out) => {
                if self
                    .latest
                    .as_ref()
                    .is_none_or(|held| held.local != out.local)
                {
                    self.choice = None;
                }
                self.latest = Some(out);
            },
            Command::Choose(local, side) => {
                if self.latest.as_ref().is_some_and(|held| held.local == local) {
                    self.choice = Some(side);
                }
            },
            Command::Look => {},
        }
    }

    fn turn(&mut self, out: &Emitter<Report>) -> Result<(), String> {
        if self.domain.is_none() {
            self.domain = Some((self.open)()?);
        }
        let domain = self
            .domain
            .as_deref()
            .ok_or("the shared store is not open")?;
        let now = domain.reached()?;
        if !self.fresh && self.seen == Some(now) {
            return Ok(());
        }
        let found = reconcile(domain, &self.copies, &self.folders)?;
        if !found.is_empty() {
            out.emit(Report::Found(found));
        }
        if let Some(latest) = &self.latest {
            let ended = exchange(domain, &self.copies, latest, self.choice)?;
            out.emit(Report::Exchanged(latest.local, ended));
            self.choice = None;
        }
        self.seen = Some(now);
        self.fresh = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_closed_store_is_tried_again_and_reported_once() {
        let root = tempfile::tempdir().unwrap();
        let (tried, tries) = std::sync::mpsc::channel();
        let open: Open = Box::new(move || {
            tried.send(()).unwrap();
            Err("Djinn is not running".into())
        });
        let every = Duration::from_millis(5);
        let sender = Sender::start(root.path(), open, every, Arc::new(|| {}));
        for _ in 0..3 {
            tries.recv_timeout(Duration::from_secs(20)).unwrap();
        }
        let told: Vec<_> = sender.reports.try_iter().collect();
        assert!(matches!(&told[..], [Report::Waiting(reason)] if reason.contains("not running")));
    }
}
