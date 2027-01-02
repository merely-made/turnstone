use std::collections::{BTreeMap, BTreeSet};

use kernel::graph::{NodeTrail, TrailVisit};

use super::forgotten::ForgottenSites;
use super::{DrawnTrail, TrailListEntry, TrailNodeView, site_label};
use crate::panes::SessionId;

type VKey = (String, u32);

pub(crate) struct TrailBuildInput<'a> {
    pub trails: &'a BTreeMap<String, NodeTrail>,
    pub live_nodes: &'a BTreeSet<String>,
    pub titles_by_url: &'a BTreeMap<String, String>,
    pub titles_by_node: &'a BTreeMap<String, String>,
    pub forgotten: &'a ForgottenSites,
    pub active_node_id: Option<&'a str>,
    pub limit: usize,
    pub foreign_session: Option<(SessionId, String)>,
}

fn visit_of<'a>(trails: &'a BTreeMap<String, NodeTrail>, key: &VKey) -> Option<&'a TrailVisit> {
    trails.get(&key.0)?.visits.get(key.1 as usize)
}

fn valid_visit(
    trails: &BTreeMap<String, NodeTrail>,
    live_nodes: &BTreeSet<String>,
    forgotten: &ForgottenSites,
    key: &VKey,
) -> bool {
    if !live_nodes.contains(&key.0) {
        return false;
    }
    let Some(visit) = visit_of(trails, key) else {
        return false;
    };
    !visit.url.trim().is_empty() && !forgotten.is_forgotten(&visit.url, visit.at_ms)
}

fn parent_of(
    trails: &BTreeMap<String, NodeTrail>,
    live_nodes: &BTreeSet<String>,
    forgotten: &ForgottenSites,
    key: &VKey,
) -> Option<VKey> {
    let trail = trails.get(&key.0)?;
    let visit = trail.visits.get(key.1 as usize)?;
    if let Some(parent_idx) = visit.parent {
        let candidate = (key.0.clone(), parent_idx);
        return valid_visit(trails, live_nodes, forgotten, &candidate).then_some(candidate);
    }
    if let Some(from) = &trail.opened_from
        && live_nodes.contains(&from.node_id)
        && let Some(parent_trail) = trails.get(&from.node_id)
    {
        if let Some((idx, _)) = parent_trail
            .visits
            .iter()
            .enumerate()
            .find(|(_, v)| v.url == from.url && v.at_ms == from.at_ms)
        {
            let candidate = (from.node_id.clone(), idx as u32);
            if valid_visit(trails, live_nodes, forgotten, &candidate) {
                return Some(candidate);
            }
        }
        if let Some((idx, _)) = parent_trail
            .visits
            .iter()
            .enumerate()
            .rev()
            .find(|(_, v)| v.url == from.url && v.at_ms <= visit.at_ms)
        {
            let candidate = (from.node_id.clone(), idx as u32);
            if valid_visit(trails, live_nodes, forgotten, &candidate) {
                return Some(candidate);
            }
        }
    }
    if let Some(by_node) = &trail.opened_by
        && live_nodes.contains(by_node)
        && let Some(parent_trail) = trails.get(by_node)
    {
        if let Some(cur) = parent_trail.current {
            let candidate = (by_node.clone(), cur);
            if valid_visit(trails, live_nodes, forgotten, &candidate)
                && visit_of(trails, &candidate).is_some_and(|v| v.at_ms <= visit.at_ms)
            {
                return Some(candidate);
            }
        }
        if let Some((idx, _)) = parent_trail
            .visits
            .iter()
            .enumerate()
            .filter(|(_, v)| v.at_ms <= visit.at_ms)
            .max_by_key(|(_, v)| (v.at_ms, v.seen_ms))
        {
            let candidate = (by_node.clone(), idx as u32);
            if valid_visit(trails, live_nodes, forgotten, &candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn resolve_title(
    key: &VKey,
    url: &str,
    trails: &BTreeMap<String, NodeTrail>,
    titles_by_url: &BTreeMap<String, String>,
    titles_by_node: &BTreeMap<String, String>,
) -> String {
    if let Some(title) = titles_by_url.get(url)
        && !title.trim().is_empty()
    {
        return title.clone();
    }
    if let Some(trail) = trails.get(&key.0)
        && trail.current == Some(key.1)
        && let Some(node_title) = titles_by_node.get(&key.0)
        && !node_title.trim().is_empty()
    {
        return node_title.clone();
    }
    super::fallback_title(url)
}

pub(crate) fn build_last_trail(input: &TrailBuildInput<'_>) -> Option<(u64, DrawnTrail)> {
    let limit = input.limit.max(1);
    let mut all_valid = Vec::new();
    for (node_id, trail) in input.trails {
        if !input.live_nodes.contains(node_id) {
            continue;
        }
        for (idx, visit) in trail.visits.iter().enumerate() {
            let key = (node_id.clone(), idx as u32);
            if !visit.url.trim().is_empty()
                && !input.forgotten.is_forgotten(&visit.url, visit.at_ms)
            {
                all_valid.push((key, visit.at_ms, visit.seen_ms));
            }
        }
    }
    let (newest, newest_at, _) = all_valid
        .iter()
        .max_by(|a, b| (a.1, a.2, &a.0).cmp(&(b.1, b.2, &b.0)))?
        .clone();

    let mut root = newest.clone();
    let mut seen_up = BTreeSet::from([root.clone()]);
    while let Some(parent) = parent_of(input.trails, input.live_nodes, input.forgotten, &root) {
        if !seen_up.insert(parent.clone()) {
            break;
        }
        root = parent;
    }

    let mut children_map: BTreeMap<VKey, Vec<VKey>> = BTreeMap::new();
    let mut parent_map: BTreeMap<VKey, VKey> = BTreeMap::new();
    for (key, _, _) in &all_valid {
        if let Some(parent) = parent_of(input.trails, input.live_nodes, input.forgotten, key)
            && parent != *key
        {
            parent_map.insert(key.clone(), parent.clone());
            children_map.entry(parent).or_default().push(key.clone());
        }
    }
    for kids in children_map.values_mut() {
        kids.sort_by_key(|k| {
            let v = visit_of(input.trails, k).expect("valid visit");
            (v.at_ms, v.seen_ms, v.url.clone(), k.clone())
        });
    }

    let mut tree_order = Vec::new();
    let mut depth_of: BTreeMap<VKey, usize> = BTreeMap::new();
    let mut stack = vec![(root.clone(), 0usize)];
    let mut visited = BTreeSet::new();
    while let Some((node, depth)) = stack.pop() {
        if !visited.insert(node.clone()) {
            continue;
        }
        depth_of.insert(node.clone(), depth);
        tree_order.push(node.clone());
        if let Some(kids) = children_map.get(&node) {
            for kid in kids.iter().rev() {
                stack.push((kid.clone(), depth + 1));
            }
        }
    }

    let current_key = input
        .active_node_id
        .and_then(|id| {
            let cur = input.trails.get(id)?.current?;
            let candidate = (id.to_owned(), cur);
            visited.contains(&candidate).then_some(candidate)
        })
        .or_else(|| {
            let cur = input.trails.get(&newest.0)?.current?;
            let candidate = (newest.0.clone(), cur);
            visited.contains(&candidate).then_some(candidate)
        })
        .unwrap_or_else(|| newest.clone());

    let title_of = |k: &VKey| -> String {
        let v = visit_of(input.trails, k).expect("valid visit");
        resolve_title(k, &v.url, input.trails, input.titles_by_url, input.titles_by_node)
    };

    let (hidden_earlier, kept_set): (usize, BTreeSet<VKey>) = if tree_order.len() > limit {
        let mut by_time = tree_order.clone();
        by_time.sort_by_key(|k| {
            let v = visit_of(input.trails, k).expect("valid visit");
            (v.at_ms, v.seen_ms, depth_of[k], k.clone())
        });
        let hidden = by_time.len() - limit;
        (hidden, by_time.into_iter().skip(hidden).collect())
    } else {
        (0, visited)
    };

    let mut col_of: BTreeMap<VKey, usize> = BTreeMap::new();
    let mut row_of: BTreeMap<VKey, usize> = BTreeMap::new();
    let mut columns: Vec<Vec<TrailNodeView>> = Vec::new();
    for key in &tree_order {
        if !kept_set.contains(key) {
            continue;
        }
        let col = parent_map
            .get(key)
            .and_then(|p| col_of.get(p))
            .map_or(0, |c| c + 1);
        col_of.insert(key.clone(), col);
        row_of.insert(key.clone(), columns.get(col).map_or(0, Vec::len));
        while columns.len() <= col {
            columns.push(Vec::new());
        }
        let v = visit_of(input.trails, key).expect("valid visit");
        let came_from = parent_map.get(key).map(&title_of);
        columns[col].push(TrailNodeView {
            title: title_of(key),
            site: site_label(&v.url),
            url: v.url.clone(),
            is_current: *key == current_key,
            came_from,
        });
    }

    let mut firsts = Vec::with_capacity(columns.len());
    let mut before = 0;
    for column in &columns {
        firsts.push(before);
        before += column.len();
    }

    let mut visit_keys: Vec<VKey> = kept_set.into_iter().collect();
    visit_keys.sort_by_key(|k| {
        let v = visit_of(input.trails, k).expect("valid visit");
        (v.at_ms, v.seen_ms, col_of[k], k.clone())
    });
    let visit_order = visit_keys
        .into_iter()
        .map(|key| {
            let v = visit_of(input.trails, &key).expect("valid visit");
            TrailListEntry {
                title: title_of(&key),
                site: site_label(&v.url),
                url: v.url.clone(),
                is_current: key == current_key,
                came_from: parent_map.get(&key).map(&title_of),
                position: firsts[col_of[&key]] + row_of[&key],
            }
        })
        .collect();

    Some((
        newest_at,
        DrawnTrail {
            hidden_earlier,
            columns,
            visit_order,
            foreign_session: input.foreign_session.clone(),
        },
    ))
}
