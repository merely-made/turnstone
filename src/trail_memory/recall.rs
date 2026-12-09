// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Mint from access history: the records laid out as events for Eidetic's
/// existing mint (synthesis D37, D39), with titles overlaid on titleless pages.
pub(super) fn recall(
    store: &mut FjallStore,
    log: &mut AccessLog,
    index: &mut Option<RecallIndex>,
    stale: &mut bool,
    dir: &Path,
    request: RecallRequest<'_>,
) -> Result<Vec<RecallHit>, String> {
    if *stale || index.is_none() {
        let titles: HashMap<&str, &str> = request
            .sources
            .iter()
            .map(|source| (source.url.as_str(), source.title.as_str()))
            .collect();
        let traces = log.traces_with_titles(&titles);
        let texts = stored_page_texts(store);
        *index = Some(RecallIndex::mint(dir, &traces, &texts)?);
        *stale = false;
    }
    let Some(index) = index.as_ref() else {
        return Err("no index".to_string());
    };
    index.search(request.query, request.limit, request.config)
}
