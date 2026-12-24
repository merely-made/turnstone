use super::clips::{Domain, fetch_kept};
use super::{Outgoing, SharedCopies};
use browsing::beside::sources;
use browsing::records::Kept;
use eidetic::capture::sealed::{SEALED_TAG, parse_id};
use kernel::graph::Graph;
use pandect::SessionId;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::time::{Duration, Instant};

const LOOKS_BETWEEN_TRIES: u32 = 20;

pub(crate) struct Outstanding {
    pub(crate) session: SessionId,
    pub(crate) unshared: Vec<String>,
    pub(crate) shared: Vec<String>,
}

pub(super) struct Sources {
    pub(super) packed: Vec<(SessionId, String, Vec<u8>, u64)>,
    kept: BTreeMap<SessionId, BTreeMap<String, Kept>>,
    settled: HashSet<(SessionId, String)>,
    fetches: VecDeque<(SessionId, String)>,
    try_again: Option<Instant>,
    between: Duration,
}

fn record(annotation: &str) -> Option<String> {
    let id = parse_id(annotation.strip_prefix(SEALED_TAG)?).ok()?;
    Some(id.0.to_hex())
}

fn shown_sources(graph: &Graph) -> BTreeSet<String> {
    let pages = graph.nodes().map(|(_, page)| page.id);
    pages
        .flat_map(|page| crate::source_capture::references(graph.facets(), page))
        .filter(|annotation| record(annotation).is_some())
        .collect()
}

pub(super) fn fetch(
    domain: &dyn Domain,
    copies: &SharedCopies,
    local: SessionId,
    annotation: &str,
) -> Result<Vec<u8>, String> {
    let id = record(annotation).ok_or("this source is not a shared one")?;
    let kept = |graph: &Graph| Ok(sources(graph)?.remove(&id));
    fetch_kept(domain, copies, local, "source", kept)
}

impl Sources {
    pub(super) fn trying_every(look: Duration) -> Self {
        Self {
            packed: Vec::new(),
            kept: BTreeMap::new(),
            settled: HashSet::new(),
            fetches: VecDeque::new(),
            try_again: None,
            between: look * LOOKS_BETWEEN_TRIES,
        }
    }

    pub(super) fn fetch(&mut self, local: SessionId, annotation: String) {
        let ask = (local, annotation);
        if !self.fetches.contains(&ask) {
            self.fetches.push_back(ask);
        }
    }

    pub(super) fn next_fetch(&mut self) -> Option<(SessionId, String)> {
        self.fetches.pop_front()
    }

    pub(super) fn wait(&mut self) {
        self.fetches.clear();
    }

    pub(super) fn settle(&mut self, local: SessionId, annotation: String) {
        self.settled.insert((local, annotation));
    }

    pub(super) fn stored(&mut self, local: SessionId, annotation: String, kept: Kept) {
        if let Some(id) = record(&annotation) {
            self.kept.entry(local).or_default().insert(id, kept);
        }
        self.settle(local, annotation);
    }

    pub(super) fn kept_in(&self, local: SessionId) -> BTreeMap<String, Kept> {
        self.kept.get(&local).cloned().unwrap_or_default()
    }

    pub(super) fn due(&self) -> bool {
        self.try_again.is_some_and(|at| at <= Instant::now())
    }

    pub(super) fn outstanding(
        &mut self,
        latest: &Outgoing,
        held: &Graph,
    ) -> Result<Option<Outstanding>, String> {
        let known = sources(held)?;
        let session = latest.local;
        let (shared, unshared): (Vec<_>, Vec<_>) = shown_sources(&latest.graph)
            .into_iter()
            .filter(|annotation| !self.settled.contains(&(session, annotation.clone())))
            .partition(|annotation| record(annotation).is_some_and(|id| known.contains_key(&id)));
        let waiting = !shared.is_empty() || !unshared.is_empty();
        self.try_again = waiting.then(|| Instant::now() + self.between);
        Ok(waiting.then_some(Outstanding {
            session,
            unshared,
            shared,
        }))
    }
}
