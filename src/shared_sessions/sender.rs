use super::clips::{fetch_clip, shown_clips, store_kept};
use super::sources::Sources;
use super::{Domain, Exchange, Folders, Found, Outgoing, SharedCopies, exchange, reconcile};
use armillary::{ActorHandle, Emitter, Wake, spawn_named};
use browsing::Side;
use browsing::beside::clips;
use browsing::records::Kept;
use domain_store::Seen;
use eidetic::ManifestId;
use pandect::SessionId;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub(crate) const LOOK_EVERY: Duration = Duration::from_secs(3);

pub(crate) enum Command {
    Send(Outgoing),
    Choose(SessionId, Side),
    KeepClip {
        local: SessionId,
        id: ManifestId,
        packed: Vec<u8>,
        now_ms: u64,
    },
    FetchClip(SessionId, ManifestId),
    KeepSource {
        local: SessionId,
        annotation: String,
        packed: Vec<u8>,
        now_ms: u64,
    },
    FetchSource(SessionId, String),
    SettleSource(SessionId, String),
    Look,
}

pub(crate) enum Report {
    Exchanged(SessionId, Exchange),
    Found(Vec<Found>),
    ClipsWanted(SessionId, Vec<ManifestId>),
    ClipFetched(ManifestId, Result<Vec<u8>, String>),
    SourcesOutstanding(super::Outstanding),
    SourceFetched(SessionId, String, Vec<u8>),
    Waiting(String),
}

pub(crate) type Open = Box<dyn FnMut() -> Result<Box<dyn Domain>, String> + Send>;

pub(crate) struct Sender {
    pub(crate) commands: ActorHandle<Command>,
    pub(crate) reports: Receiver<Report>,
}

struct Work {
    open: Open,
    domain: Option<Box<dyn Domain>>,
    copies: SharedCopies,
    folders: Folders,
    latest: Option<Outgoing>,
    choice: Option<Side>,
    seen: Option<Seen>,
    fresh: bool,
    problem: Option<String>,
    packed: Vec<(SessionId, ManifestId, Vec<u8>, u64)>,
    kept: BTreeMap<SessionId, BTreeMap<String, Kept>>,
    asked: HashSet<(SessionId, ManifestId)>,
    fetches: Vec<(SessionId, ManifestId)>,
    sources: Sources,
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
            packed: Vec::new(),
            kept: BTreeMap::new(),
            asked: HashSet::new(),
            fetches: Vec::new(),
            sources: Sources::trying_every(every),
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
            self.fetch(&out);
            let began = Instant::now();
            while self.fetch_source(&out) && began.elapsed() < every {}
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
            Command::KeepClip {
                local,
                id,
                packed,
                now_ms,
            } => self.packed.push((local, id, packed, now_ms)),
            Command::FetchClip(local, id) => self.fetches.push((local, id)),
            Command::KeepSource {
                local,
                annotation,
                packed,
                now_ms,
            } => self
                .sources
                .packed
                .push((local, annotation, packed, now_ms)),
            Command::FetchSource(local, annotation) => self.sources.fetch(local, annotation),
            Command::SettleSource(local, annotation) => self.sources.settle(local, annotation),
            Command::Look => {},
        }
    }

    fn open(&mut self) -> Result<&dyn Domain, String> {
        if self.domain.is_none() {
            self.domain = Some((self.open)()?);
        }
        let domain = self.domain.as_deref();
        domain.ok_or_else(|| "the shared store is not open".into())
    }

    fn fetch(&mut self, out: &Emitter<Report>) {
        for (local, id) in std::mem::take(&mut self.fetches) {
            let copies = self.copies.clone();
            let fetched = self
                .open()
                .and_then(|domain| fetch_clip(domain, &copies, local, id));
            out.emit(Report::ClipFetched(id, fetched));
        }
    }

    fn fetch_source(&mut self, out: &Emitter<Report>) -> bool {
        let Some((local, annotation)) = self.sources.next_fetch() else {
            return false;
        };
        let copies = self.copies.clone();
        let fetched = self
            .open()
            .and_then(|domain| super::sources::fetch(domain, &copies, local, &annotation));
        match fetched {
            Ok(packed) => {
                out.emit(Report::SourceFetched(local, annotation, packed));
                true
            },
            Err(reason) => {
                tracing::debug!(%reason, "a saved source waits for its device");
                self.sources.wait();
                false
            },
        }
    }

    fn store_packed(&mut self, out: &Emitter<Report>) {
        for (local, id, packed, now_ms) in std::mem::take(&mut self.packed) {
            let stored = self
                .open()
                .and_then(|domain| store_kept(domain, packed, now_ms));
            match stored {
                Ok(kept) => {
                    let clips = self.kept.entry(local).or_default();
                    clips.insert(id.0.to_hex(), kept);
                    self.fresh = true;
                },
                Err(reason) => {
                    self.asked.remove(&(local, id));
                    out.emit(Report::Waiting(format!("a clip was not shared: {reason}")));
                },
            }
        }
        for (local, annotation, packed, now_ms) in std::mem::take(&mut self.sources.packed) {
            let stored = self
                .open()
                .and_then(|domain| store_kept(domain, packed, now_ms));
            match stored {
                Ok(kept) => {
                    self.sources.stored(local, annotation, kept);
                    self.fresh = true;
                },
                Err(reason) => {
                    out.emit(Report::Waiting(format!(
                        "a source was not shared: {reason}"
                    )));
                },
            }
        }
    }

    fn want_clips(&mut self, latest: &Outgoing, out: &Emitter<Report>) -> Result<(), String> {
        let Some((_, held)) = self.copies.load(latest.local)?.and_then(|copy| copy.held) else {
            return Ok(());
        };
        let known = clips(&held)?;
        let wanted: Vec<_> = shown_clips(&latest.graph)
            .into_iter()
            .filter(|id| !known.contains_key(&id.0.to_hex()))
            .filter(|id| self.asked.insert((latest.local, *id)))
            .collect();
        if !wanted.is_empty() {
            out.emit(Report::ClipsWanted(latest.local, wanted));
        }
        Ok(())
    }

    fn turn(&mut self, out: &Emitter<Report>) -> Result<(), String> {
        self.open()?;
        self.store_packed(out);
        let domain = self
            .domain
            .as_deref()
            .ok_or("the shared store is not open")?;
        let now = domain.reached()?;
        let again = self.sources.due() && self.latest.is_some();
        if !self.fresh && !again && self.seen == Some(now) {
            return Ok(());
        }
        let found = reconcile(domain, &self.copies, &self.folders)?;
        if !found.is_empty() {
            out.emit(Report::Found(found));
        }
        if let Some(mut latest) = self.latest.clone() {
            latest.clips = self.kept.get(&latest.local).cloned().unwrap_or_default();
            latest.sources = self.sources.kept_in(latest.local);
            let ended = exchange(domain, &self.copies, &latest, self.choice)?;
            self.want_clips(&latest, out)?;
            let held = self.copies.load(latest.local)?.and_then(|copy| copy.held);
            if let Some((_, held)) = held
                && let Some(outstanding) = self.sources.outstanding(&latest, &held)?
            {
                out.emit(Report::SourcesOutstanding(outstanding));
            }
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
