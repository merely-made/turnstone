// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Recompute suggestions while respecting the shell's configured visible-row
/// limit. The legacy entry point above preserves its existing six node rows
/// plus one literal-address row behavior for callers outside the host.
pub fn recompute_suggestions_with_limit(
    state: &mut OmnibarState,
    canvas: &Canvas,
    actions: &[(String, crate::action::Action)],
    recall: &[crate::action::RecallHit],
    row_limit: usize,
) {
    state.suggestions.clear();

    // A line that opened holding its address stays quiet until edited (D23).
    if state.all_selected {
        state.selected = 0;
        return;
    }

    let command = state.command_query().map(|query| query.trim().to_lowercase());
    let text = state.text.trim();

    if let Some(needle) = command {
        // The actions lane FILTERS the catalog it is given, in the order it is
        // given. The composition (contextual rows leading the static registry)
        // belongs to `App::available_actions`, so the lane, the snapshot, and
        // the automation runner all offer and resolve the same list.
        state.suggestions.extend(
            actions
                .iter()
                .cloned()
                .filter(|(label, _)| needle.is_empty() || label.to_lowercase().contains(&needle))
                .map(|(label, action)| Suggestion::Act { label, action }),
        );
        if state.suggestions.is_empty() {
            state
                .suggestions
                .push(Suggestion::Hint("no matching action"));
        }
        state.suggestions.truncate(row_limit.max(1));
        state.selected = state.selected.min(state.suggestions.len() - 1);
        return;
    }

    if text.is_empty() {
        state
            .suggestions
            .push(Suggestion::Hint("type an address, or > for actions"));
        state.selected = 0;
        return;
    }

    // The web row holds its own seat inside the limit, wherever it lands.
    let web = state.web.as_ref().map(|lane| (lane.leads, lane.row(text)));
    let from_page = state.page.is_some() || state.new_tile;
    let seats = row_limit;
    let row_limit = seats.saturating_sub(usize::from(web.is_some())).max(1);

    // Find: match existing nodes on label / host / url, newest visit first.
    let needle = text.to_lowercase();
    let graph = canvas.graph();
    let mut matches: Vec<(std::time::SystemTime, Suggestion)> = graph
        .nodes()
        .filter_map(|(key, node)| {
            let label = graph.node_display_label(key);
            let host = url::Url::parse(node.url())
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_default();
            let url = node.url().to_string();
            let hit = label.to_lowercase().contains(&needle)
                || host.to_lowercase().contains(&needle)
                || url.to_lowercase().contains(&needle);
            hit.then(|| {
                (
                    graph
                        .node_last_visited(key)
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH),
                    Suggestion::Node {
                        id: node.id,
                        url,
                        label,
                        host,
                    },
                )
            })
        })
        .collect();
    matches.sort_by(|a, b| b.0.cmp(&a.0));
    state
        .suggestions
        .extend(matches.into_iter().take(MAX_NODE_MATCHES).map(|(_, s)| s));

    // Go: address-shaped input opens (mint-or-select + fetch).
    if let Some(url) = normalize_address(text) {
        state.suggestions.push(Suggestion::Go { url });
    }

    // Recall: pages this persona visited before, from browsing memory. They
    // land AFTER the go row deliberately — a full address typed into the line
    // must keep committing to itself on Enter, whatever the trail remembers.
    // A page still in the graph already showed as a Node row above, so the
    // lane skips it rather than saying the same page twice.
    let shown: Vec<String> = state
        .suggestions
        .iter()
        .filter_map(|s| match s {
            Suggestion::Node { url, .. } | Suggestion::Go { url } => Some(url.clone()),
            _ => None,
        })
        .collect();
    let recall_rows: Vec<Suggestion> = recall
        .iter()
        .filter(|hit| !shown.contains(&hit.url))
        .map(|hit| Suggestion::Recall {
            url: hit.url.clone(),
            title: hit.title.clone(),
            at_ms: hit.at_ms,
        })
        .collect();
    if !recall_rows.is_empty() {
        // The lane needs a footing inside the configured budget, which is
        // sized for six node matches plus the go row — without one, a busy
        // graph would silently swallow every recalled page. So recall is
        // guaranteed a small share by displacing the LEAST-RECENT node
        // matches, never by growing the list past the row limit the setting
        // asked for. The go row is never displaced: it is what Enter commits.
        let go_row = matches!(state.suggestions.last(), Some(Suggestion::Go { .. }))
            .then(|| state.suggestions.pop())
            .flatten();
        let footing = recall_rows.len().min((row_limit / 3).max(1));
        let node_budget = row_limit
            .saturating_sub(footing + usize::from(go_row.is_some()))
            .max(1);
        state.suggestions.truncate(node_budget);
        state.suggestions.extend(go_row);
        state.suggestions.extend(recall_rows);
    }

    state.suggestions.truncate(row_limit);
    // From a page a typed address leads, whatever plain text does (D18).
    let go = state
        .suggestions
        .iter()
        .position(|row| matches!(row, Suggestion::Go { .. }));
    if let (true, Some(at)) = (from_page, go) {
        let row = state.suggestions.remove(at);
        state.suggestions.insert(0, row);
    }
    match web {
        Some((true, row)) if go.is_none() => state.suggestions.insert(0, row),
        Some((_, row)) => state.suggestions.push(row),
        None => {},
    }
    if state.suggestions.is_empty() {
        state
            .suggestions
            .push(Suggestion::Hint("no matching nodes; enter an address"));
    }
    state.suggestions.truncate(seats.max(1));
    state.selected = state.selected.min(state.suggestions.len() - 1);
}
