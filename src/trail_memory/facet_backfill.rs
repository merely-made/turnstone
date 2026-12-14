// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! History store to node facets (synthesis D67). A visit filed into a session's
//! store while that session was closed (held while locked, D51) is in the
//! store and not in its node's facet, which is the copy that syncs. When the
//! session opens, those visits are appended to their nodes' facets through
//! the path a live visit takes, so the visited address is kept.

use std::collections::HashSet;

use pandect::access::AccessRecord;
use uuid::Uuid;

/// Append to its node's facet each of `records` that the open graphs' facets
/// lack. A record's node is its container; a record whose container is no
/// node of an open graph (a visit with no node hangs on an address-derived
/// container) is skipped, and so is one whose node is gone. How many were
/// added: a second pass adds none.
pub(crate) fn copy_into_facets(app: &mut crate::app::App, records: &[AccessRecord]) -> usize {
    let held: HashSet<Uuid> = super::access_facet::facet_records(app)
        .iter()
        .map(|record| record.record_id)
        .collect();
    let mut added = 0;
    for record in records.iter().filter(|r| !held.contains(&r.record_id)) {
        if app
            .graph_runtimes
            .graph_containing_member(record.container_id)
            .is_none()
        {
            continue;
        }
        match super::access_facet::append(app, record.container_id, record) {
            Ok(true) => added += 1,
            Ok(false) => {},
            Err(error) => {
                tracing::warn!(%error, "access history: stored visit not copied to its node");
            },
        }
    }
    added
}

/// Open a session and wait for the store's answer, as the shell's update
/// drain would deliver it.
#[cfg(test)]
pub(crate) fn open_and_copy(
    feed: &mut super::TrailFeed,
    app: &mut crate::app::App,
    trail: &armillary::ActorHandle<super::TrailCommand>,
    updates: &std::sync::mpsc::Receiver<crate::action::Update>,
) {
    feed.open_session(app, trail);
    loop {
        let update = updates
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the history store answers a session open");
        if matches!(update, crate::action::Update::StoredVisits(_)) {
            app.apply_update(update);
            return;
        }
    }
}
