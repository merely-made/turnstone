use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use eidetic::browsing::frecency::{FrecencyConfig, frecency_by};
use eidetic::browsing::{BrowsingTrace, PageRef, TraceEvent};
use kernel::graph::NodeTrail;
use pandect::HistorySessions;

pub(crate) use super::digest::{
    CurrentReadingEntry, CurrentSessionInput, DigestCache, DigestRequest, reading_entries_from_state,
};
use super::digest::{
    CachedSession, FileStamp, RawNodes, ScoredAddress, SessionDigest, UnfinishedCandidate,
    access_sequence, collect_live_graph_nodes, collect_snapshot_nodes, map_access_transition,
    map_transition,
};
use super::forgotten::ForgottenSites;
use super::trail::{TrailBuildInput, build_last_trail};
use super::{
    HistoryPageModel, OMIT_TRAIL_FROM_KEEP_COMING_BACK, RecurringRow, UnfinishedRow, site_label,
};
use crate::panes::SessionId;
use crate::reading_view::ReadingState;
use crate::session::manifest_store::ManifestStore;
use crate::session::{session_dir, sessions_root};

#[allow(clippy::too_many_arguments)]
fn digest_from_parts(
    session_id: SessionId,
    session_name: String,
    is_foreign: bool,
    trails: &BTreeMap<String, NodeTrail>,
    nodes: &RawNodes,
    reading_entries: &[CurrentReadingEntry],
    forgotten: &ForgottenSites,
    active_node_id: Option<&str>,
    trail_limit: usize,
) -> SessionDigest {
    let foreign_tag = is_foreign.then(|| (session_id, session_name.clone()));
    let last_trail = build_last_trail(&TrailBuildInput {
        trails,
        live_nodes: &nodes.live_nodes,
        titles_by_url: &nodes.titles_by_url,
        titles_by_node: &nodes.titles_by_node,
        forgotten,
        active_node_id,
        limit: trail_limit,
        foreign_session: foreign_tag,
    });

    let mut ordered_events = Vec::new();
    let mut seen_visit_stamps = BTreeSet::new();
    let mut latest_by_url: BTreeMap<String, u64> = BTreeMap::new();
    let mut latest_by_node: BTreeMap<String, u64> = BTreeMap::new();
    for (node_id, trail) in trails {
        if !nodes.live_nodes.contains(node_id) {
            continue;
        }
        for (visit_idx, visit) in trail.visits.iter().enumerate() {
            let url = visit.url.trim();
            if url.is_empty() || forgotten.is_forgotten(url, visit.at_ms) {
                continue;
            }
            seen_visit_stamps.insert((url.to_owned(), visit.at_ms));
            let entry = latest_by_url.entry(url.to_owned()).or_insert(0);
            *entry = (*entry).max(visit.at_ms);
            let node_entry = latest_by_node.entry(node_id.clone()).or_insert(0);
            *node_entry = (*node_entry).max(visit.at_ms);
            let referring_url = visit
                .parent
                .and_then(|parent_idx| trail.visits.get(parent_idx as usize))
                .map(|parent| parent.url.trim())
                .or_else(|| {
                    trail
                        .opened_from
                        .as_ref()
                        .filter(|from| nodes.live_nodes.contains(&from.node_id))
                        .map(|from| from.url.trim())
                })
                .filter(|from_url| !from_url.is_empty() && *from_url != url);
            ordered_events.push((
                (visit.at_ms, visit.seen_ms, visit_idx as u64, node_id.clone()),
                TraceEvent {
                    from: referring_url.map(|from_url| PageRef {
                        url: from_url.to_owned(),
                        title: None,
                    }),
                    to: PageRef {
                        url: url.to_owned(),
                        title: None,
                    },
                    transition: map_transition(visit.transition),
                    at_ms: visit.at_ms,
                    dwell_ms: None,
                    candidates: Vec::new(),
                },
            ));
        }
    }
    for record in &nodes.facet_records {
        let url = record.address.trim();
        if url.is_empty()
            || forgotten.is_forgotten(url, record.at_ms)
            || !seen_visit_stamps.insert((url.to_owned(), record.at_ms))
        {
            continue;
        }
        let node_id = record.container_id.to_string();
        let entry = latest_by_url.entry(url.to_owned()).or_insert(0);
        *entry = (*entry).max(record.at_ms);
        let node_entry = latest_by_node.entry(node_id).or_insert(0);
        *node_entry = (*node_entry).max(record.at_ms);
        let (seg, idx) = access_sequence(record);
        ordered_events.push((
            (record.at_ms, seg, idx, record.record_id.to_string()),
            TraceEvent {
                from: record
                    .referring_address
                    .as_deref()
                    .map(str::trim)
                    .filter(|u| !u.is_empty())
                    .map(|u| PageRef {
                        url: u.to_owned(),
                        title: None,
                    }),
                to: PageRef {
                    url: url.to_owned(),
                    title: None,
                },
                transition: map_access_transition(record.transition),
                at_ms: record.at_ms,
                dwell_ms: record.dwell_ms,
                candidates: Vec::new(),
            },
        ));
    }

    ordered_events.sort_by(|a, b| a.0.cmp(&b.0));
    let events: Vec<TraceEvent> = ordered_events.into_iter().map(|(_, ev)| ev).collect();
    let ref_ms = events.last().map_or(0, |e| e.at_ms);
    let frecency_cfg = FrecencyConfig::default();
    let scored = if events.is_empty() {
        Vec::new()
    } else {
        let titles: std::collections::HashMap<&str, &str> = nodes
            .titles_by_url
            .iter()
            .map(|(u, t)| (u.as_str(), t.as_str()))
            .collect();
        let trace = BrowsingTrace::from_events(session_id.as_uuid().to_string(), events)
            .with_titles(&titles);
        frecency_by(&[trace], ref_ms, &frecency_cfg, |e| e.to.url.clone())
            .into_iter()
            .filter(|(_, score)| *score > 0.0)
            .map(|(url, score_at_ref)| ScoredAddress {
                title: nodes
                    .titles_by_url
                    .get(&url)
                    .cloned()
                    .unwrap_or_else(|| super::fallback_title(&url)),
                latest_at_ms: latest_by_url.get(&url).copied().unwrap_or(0),
                url,
                score_at_ref,
                ref_ms,
            })
            .collect()
    };

    let mut unfinished = Vec::new();
    for entry in reading_entries {
        let Some((url, title)) = nodes.url_by_uuid.get(&entry.member) else {
            continue;
        };
        let last_visited_ms = latest_by_node
            .get(&entry.member.to_string())
            .copied()
            .unwrap_or(0);
        if url.trim().is_empty() || forgotten.is_forgotten(url, last_visited_ms) {
            continue;
        }
        unfinished.push(UnfinishedCandidate {
            member: entry.member,
            url: url.clone(),
            title: title.clone(),
            progress: entry.progress,
            anchor: entry.anchor.clone(),
            last_visited_ms,
        });
    }

    SessionDigest {
        session_id,
        session_name,
        last_trail,
        scored,
        unfinished,
    }
}

fn load_foreign_session_digest(
    cache: &mut DigestCache,
    data_root: &Path,
    session_id: SessionId,
    session_name: String,
    forgotten: &ForgottenSites,
    trail_limit: usize,
) -> Result<SessionDigest, String> {
    let dir = session_dir(data_root, session_id);
    let graph_path = dir.join(pandect::session_graph_store::GRAPH_FILE);
    let reading_path = dir.join("reading-projections.json");
    let graph_stamp = FileStamp::of(&graph_path).map_err(|e| e.to_string())?;
    let reading_stamp = FileStamp::of(&reading_path).map_err(|e| e.to_string())?;

    if let Some(cached) = cache.foreign.get(&session_id)
        && cached.graph_stamp == graph_stamp
        && cached.reading_stamp == reading_stamp
        && cached.trail_limit == trail_limit
        && &cached.forgotten == forgotten
        && cached.session_name == session_name
    {
        return Ok(cached.digest.clone());
    }

    let reading_state = ReadingState::load_with_limits(&dir, Default::default());
    let reading_entries = if reading_state.load_error.is_none() {
        reading_entries_from_state(&reading_state)
    } else {
        Vec::new()
    };

    let digest = match crate::session_graph_file::load_profiled_snapshot(&graph_path)
        .map_err(|e| e.to_string())?
    {
        Some(profiled) => {
            let nodes = collect_snapshot_nodes(&profiled.snapshot);
            let trails = profiled.snapshot.navigation.trails();
            drop(profiled);
            digest_from_parts(
                session_id,
                session_name.clone(),
                true,
                &trails,
                &nodes,
                &reading_entries,
                forgotten,
                None,
                trail_limit,
            )
        },
        None => SessionDigest {
            session_id,
            session_name: session_name.clone(),
            ..Default::default()
        },
    };

    cache.foreign.insert(
        session_id,
        CachedSession {
            graph_stamp,
            reading_stamp,
            trail_limit,
            forgotten: forgotten.clone(),
            session_name,
            digest: digest.clone(),
        },
    );
    Ok(digest)
}

fn manifest_label(manifest: &pandect::GraphSessionManifest) -> String {
    manifest
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            let text = manifest.session_id.as_uuid().to_string();
            format!("Session {}", &text[..8])
        })
}

pub(crate) fn build_model(cache: &mut DigestCache, req: &DigestRequest) -> HistoryPageModel {
    let forgotten = ForgottenSites::load(&req.data_root);
    let current_digest = {
        let nodes = collect_live_graph_nodes(&req.current.graph, &req.current.removed_node_ids);
        let trails = req.current.graph.navigation().trails();
        digest_from_parts(
            req.current.session_id,
            req.current.session_name.clone(),
            false,
            &trails,
            &nodes,
            &req.current.reading,
            &forgotten,
            req.current.active_node_id.as_deref(),
            req.config.trail_pages,
        )
    };

    let mut digests = vec![current_digest];
    let mut unreadable_sessions = 0usize;

    if req.config.sessions == HistorySessions::All && !req.data_root.as_os_str().is_empty() {
        let mut store = ManifestStore::new();
        let root = sessions_root(&req.data_root);
        let current_dir = req.current.session_id.as_uuid().to_string();
        if root.exists() {
            match store.load_from_disk(&root) {
                Ok(report) => {
                    unreadable_sessions += report
                        .failed
                        .iter()
                        .filter(|failure| failure.dir_name != current_dir)
                        .count();
                },
                Err(_) => unreadable_sessions += 1,
            }
        }
        let mut manifests: Vec<_> = store
            .iter()
            .filter_map(|(_, m)| {
                (m.session_id != req.current.session_id
                    && m.persona_id == req.current.persona_id
                    && m.trashed.is_none())
                .then(|| m.clone())
            })
            .collect();
        manifests.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        for manifest in manifests {
            let name = manifest_label(&manifest);
            match load_foreign_session_digest(
                cache,
                &req.data_root,
                manifest.session_id,
                name,
                &forgotten,
                req.config.trail_pages,
            ) {
                Ok(digest) => digests.push(digest),
                Err(_) => unreadable_sessions += 1,
            }
        }
    }

    let last_trail = digests
        .iter()
        .filter_map(|d| {
            let (at, trail) = d.last_trail.as_ref()?;
            let is_current = d.session_id == req.current.session_id;
            Some(((*at, is_current), trail.clone()))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, trail)| trail);

    let mut trail_urls = BTreeSet::new();
    if OMIT_TRAIL_FROM_KEEP_COMING_BACK
        && req.config.last_trail
        && let Some(trail) = &last_trail
    {
        for entry in &trail.visit_order {
            trail_urls.insert(entry.url.clone());
        }
    }

    let max_ref = digests
        .iter()
        .flat_map(|d| d.scored.iter().map(|s| s.ref_ms))
        .max()
        .unwrap_or(0);
    let now_ms = req.now_ms.max(max_ref);
    let frecency_cfg = FrecencyConfig::default();

    struct AggRow {
        score: f64,
        best_at: (u64, bool),
        title: String,
        session_id: SessionId,
        session_name: String,
    }
    let mut grouped: BTreeMap<String, AggRow> = BTreeMap::new();
    for digest in &digests {
        let is_current = digest.session_id == req.current.session_id;
        for item in &digest.scored {
            if trail_urls.contains(&item.url) {
                continue;
            }
            let contribution = item.score_at_ref * frecency_cfg.decay(now_ms, item.ref_ms);
            let stamp = (item.latest_at_ms, is_current);
            grouped
                .entry(item.url.clone())
                .and_modify(|agg| {
                    agg.score += contribution;
                    if stamp > agg.best_at {
                        agg.best_at = stamp;
                        agg.title = item.title.clone();
                        agg.session_id = digest.session_id;
                        agg.session_name = digest.session_name.clone();
                    }
                })
                .or_insert_with(|| AggRow {
                    score: contribution,
                    best_at: stamp,
                    title: item.title.clone(),
                    session_id: digest.session_id,
                    session_name: digest.session_name.clone(),
                });
        }
    }

    let mut recurring: Vec<RecurringRow> = grouped
        .into_iter()
        .filter(|(_, agg)| agg.score > 0.0)
        .map(|(url, agg)| RecurringRow {
            site: site_label(&url),
            title: agg.title,
            url,
            score: agg.score,
            foreign_session: (agg.session_id != req.current.session_id)
                .then_some((agg.session_id, agg.session_name)),
        })
        .collect();
    recurring.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.url.cmp(&b.url))
    });
    recurring.truncate(req.config.list_rows);

    let threshold = f32::from(req.config.unfinished_percent) / 100.0;
    let mut unfinished_candidates: Vec<(u64, bool, UnfinishedRow)> = Vec::new();
    let mut seen_urls = BTreeSet::new();
    for digest in &digests {
        let is_current = digest.session_id == req.current.session_id;
        for cand in &digest.unfinished {
            if cand.progress.done
                || cand.progress.furthest <= 0.0
                || cand.progress.furthest >= threshold
            {
                continue;
            }
            if !seen_urls.insert(cand.url.clone()) {
                continue;
            }
            let percent = (cand.progress.furthest * 100.0).round().clamp(1.0, 99.0) as u8;
            unfinished_candidates.push((
                cand.last_visited_ms,
                is_current,
                UnfinishedRow {
                    session: digest.session_id,
                    foreign_session: (!is_current).then(|| digest.session_name.clone()),
                    member: cand.member,
                    title: cand.title.clone(),
                    site: site_label(&cand.url),
                    url: cand.url.clone(),
                    percent,
                    anchor: cand.anchor.clone(),
                    scroll_y: cand.progress.scroll_y,
                },
            ));
        }
    }
    unfinished_candidates.sort_by(|a, b| (b.1, b.0).cmp(&(a.1, a.0)));
    let unfinished = unfinished_candidates
        .into_iter()
        .take(req.config.list_rows)
        .map(|(_, _, row)| row)
        .collect();

    HistoryPageModel {
        scope: req.config.sessions,
        last_trail,
        unfinished,
        keep_coming_back: recurring,
        unreadable_sessions,
    }
}

pub(crate) fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
