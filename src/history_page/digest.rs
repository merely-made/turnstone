use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use eidetic::browsing::TraceTransition;
use incipit_session::access::{AccessAction, AccessRecord, AccessTransition, access_history};
use kernel::graph::{Graph, NodeHistoryTransitionKind};
use kernel::persistence::GraphSnapshot;
use pandect::PersonaId;
use uuid::Uuid;

use super::forgotten::ForgottenSites;
use super::{DrawnTrail, EffectiveHistoryConfig};
use crate::panes::SessionId;
use crate::reading_view::{ReadingProgress, ReadingState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FileStamp {
    pub path: PathBuf,
    pub len: u64,
    pub modified: Option<SystemTime>,
}

impl FileStamp {
    pub fn of(path: &Path) -> std::io::Result<Option<Self>> {
        match std::fs::metadata(path) {
            Ok(meta) => Ok(Some(Self {
                path: path.to_path_buf(),
                len: meta.len(),
                modified: meta.modified().ok(),
            })),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ScoredAddress {
    pub url: String,
    pub title: String,
    pub score_at_ref: f64,
    pub ref_ms: u64,
    pub latest_at_ms: u64,
}

#[derive(Clone, Debug)]
pub(super) struct UnfinishedCandidate {
    pub member: Uuid,
    pub url: String,
    pub title: String,
    pub progress: ReadingProgress,
    pub anchor: Option<tabard::ReadingAnchor>,
    pub last_visited_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SessionDigest {
    pub(super) session_id: SessionId,
    pub(super) session_name: String,
    pub(super) last_trail: Option<(u64, DrawnTrail)>,
    pub(super) scored: Vec<ScoredAddress>,
    pub(super) unfinished: Vec<UnfinishedCandidate>,
}

pub(super) struct CachedSession {
    pub graph_stamp: Option<FileStamp>,
    pub reading_stamp: Option<FileStamp>,
    pub trail_limit: usize,
    pub forgotten: ForgottenSites,
    pub session_name: String,
    pub digest: SessionDigest,
}

#[derive(Default)]
pub(crate) struct DigestCache {
    pub(super) foreign: HashMap<SessionId, CachedSession>,
}

#[derive(Clone)]
pub(crate) struct CurrentReadingEntry {
    pub member: Uuid,
    pub progress: ReadingProgress,
    pub anchor: Option<tabard::ReadingAnchor>,
}

pub struct RawNodes {
    pub(super) live_nodes: BTreeSet<String>,
    pub(super) titles_by_url: BTreeMap<String, String>,
    pub(super) titles_by_node: BTreeMap<String, String>,
    pub(super) url_by_uuid: BTreeMap<Uuid, (String, String)>,
    pub(super) facet_records: Vec<AccessRecord>,
}

#[derive(Clone)]
pub(crate) struct CurrentSessionInput {
    pub session_id: SessionId,
    pub session_name: String,
    pub persona_id: PersonaId,
    pub graph: Graph,
    pub removed_node_ids: Arc<BTreeSet<String>>,
    pub active_node_id: Option<String>,
    pub reading: Vec<CurrentReadingEntry>,
}

impl CurrentSessionInput {
    pub fn from_graph(
        session_id: SessionId,
        session_name: String,
        persona_id: PersonaId,
        graph: &Graph,
        removed_node_ids: BTreeSet<String>,
        active_node_id: Option<String>,
        reading: Vec<CurrentReadingEntry>,
    ) -> Self {
        Self {
            session_id,
            session_name,
            persona_id,
            graph: graph.clone(),
            removed_node_ids: Arc::new(removed_node_ids),
            active_node_id,
            reading,
        }
    }
}

#[derive(Clone)]
pub(crate) struct DigestRequest {
    pub generation: u64,
    pub user_initiated: bool,
    pub config: EffectiveHistoryConfig,
    pub data_root: PathBuf,
    pub current: CurrentSessionInput,
    pub now_ms: u64,
}

pub(super) fn map_transition(kind: Option<NodeHistoryTransitionKind>) -> TraceTransition {
    use NodeHistoryTransitionKind as K;
    match kind {
        Some(K::LinkClick) => TraceTransition::LinkClick,
        Some(K::UrlTyped) => TraceTransition::UrlTyped,
        Some(K::Back) => TraceTransition::Back,
        Some(K::Forward) => TraceTransition::Forward,
        Some(K::Reload) => TraceTransition::Reload,
        Some(K::Redirect) => TraceTransition::Redirect,
        Some(K::TabSpawn) => TraceTransition::TabSpawn,
        Some(K::Restore) => TraceTransition::Restore,
        Some(K::Imported) => TraceTransition::Imported,
        Some(K::Unknown) | None => TraceTransition::Unknown,
    }
}

pub(super) fn map_access_transition(transition: AccessTransition) -> TraceTransition {
    match transition {
        AccessTransition::LinkClick => TraceTransition::LinkClick,
        AccessTransition::UrlTyped => TraceTransition::UrlTyped,
        AccessTransition::Back => TraceTransition::Back,
        AccessTransition::Forward => TraceTransition::Forward,
        AccessTransition::Reload => TraceTransition::Reload,
        AccessTransition::Redirect => TraceTransition::Redirect,
        AccessTransition::TabSpawn => TraceTransition::TabSpawn,
        AccessTransition::Restore => TraceTransition::Restore,
        AccessTransition::Imported => TraceTransition::Imported,
        AccessTransition::Unknown => TraceTransition::Unknown,
    }
}

pub(super) fn access_sequence(record: &AccessRecord) -> (u64, u64) {
    record
        .source_event_id
        .as_deref()
        .and_then(|id| {
            let (segment, index) = id.split_once(':')?;
            Some((segment.parse().ok()?, index.parse().ok()?))
        })
        .unwrap_or((u64::MAX, u64::MAX))
}

pub(super) fn collect_live_graph_nodes(graph: &Graph, removed: &BTreeSet<String>) -> RawNodes {
    let mut live_nodes = BTreeSet::new();
    let mut titles_by_url = BTreeMap::new();
    let mut titles_by_node = BTreeMap::new();
    let mut url_by_uuid = BTreeMap::new();
    let mut facet_records = Vec::new();
    for (key, node) in graph.nodes() {
        let id_str = node.id.to_string();
        if removed.contains(&id_str) {
            continue;
        }
        live_nodes.insert(id_str.clone());
        let url = node.url().to_owned();
        let trimmed = node.title.trim();
        let display = if trimmed.is_empty() || trimmed == url {
            super::fallback_title(&url)
        } else {
            titles_by_node.insert(id_str, trimmed.to_owned());
            titles_by_url.insert(url.clone(), trimmed.to_owned());
            trimmed.to_owned()
        };
        url_by_uuid.insert(node.id, (url, display));
        if let Ok(history) = access_history(graph, key) {
            facet_records.extend(
                history
                    .records
                    .into_iter()
                    .filter(|r| r.action == AccessAction::Open),
            );
        }
    }
    RawNodes {
        live_nodes,
        titles_by_url,
        titles_by_node,
        url_by_uuid,
        facet_records,
    }
}

pub(super) fn collect_snapshot_nodes(snapshot: &GraphSnapshot) -> RawNodes {
    let mut live_nodes = BTreeSet::new();
    let mut titles_by_url = BTreeMap::new();
    let mut titles_by_node = BTreeMap::new();
    let mut url_by_uuid = BTreeMap::new();
    for node in &snapshot.nodes {
        live_nodes.insert(node.node_id.clone());
        let trimmed = node.title.trim();
        let display = if trimmed.is_empty() || trimmed == node.url {
            super::fallback_title(&node.url)
        } else {
            titles_by_node.insert(node.node_id.clone(), trimmed.to_owned());
            titles_by_url.insert(node.url.clone(), trimmed.to_owned());
            trimmed.to_owned()
        };
        if let Ok(id) = node.node_id.parse::<Uuid>() {
            url_by_uuid.insert(id, (node.url.clone(), display));
        }
    }
    RawNodes {
        live_nodes,
        titles_by_url,
        titles_by_node,
        url_by_uuid,
        facet_records: Vec::new(),
    }
}

pub(crate) fn reading_entries_from_state(reading: &ReadingState) -> Vec<CurrentReadingEntry> {
    let mut by_member: BTreeMap<Uuid, CurrentReadingEntry> = BTreeMap::new();
    for (&target, &progress) in &reading.progress {
        let anchor = reading.anchors.get(&target).cloned();
        by_member
            .entry(target.member)
            .and_modify(|existing| {
                if progress.done {
                    existing.progress.done = true;
                }
                if progress.furthest > existing.progress.furthest {
                    existing.progress.furthest = progress.furthest;
                    existing.progress.scroll_y = progress.scroll_y.or(existing.progress.scroll_y);
                }
                if existing.anchor.is_none() {
                    existing.anchor = anchor.clone();
                }
            })
            .or_insert(CurrentReadingEntry {
                member: target.member,
                progress,
                anchor,
            });
    }
    by_member.into_values().collect()
}
