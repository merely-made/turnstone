// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Shared focus/record mirror bridging contributed `MereView` panes
//! (`ResidentGraph` and `InvitedGraph`) into Turnstone's native Inspector
//! and context spine (synthesis plan P3).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chirograph::PortableCardV1;
use mere_view::ViewStatus;

use crate::panes::{PaneSource, SourceRef};

pub(crate) const CSS: &str = "
.resident-graph-toolbar { height: 32px; }
.resident-graph { display: flex; flex-direction: column; color: var(--tabard-color-text, rgb(220, 226, 238)); }
.resident-graph .mere-view-bar { padding-inline: 8px; }
.resident-graph button:not(.graph-canvas-swatch-node) { color: inherit; background: var(--tabard-color-surface, rgb(28, 34, 50)); border: 1px solid var(--tabard-color-text-dim, rgb(120, 130, 150)); border-radius: 4px; padding: 3px 6px; }
.resident-graph button[aria-pressed=true]:not(.graph-canvas-swatch-node) { background: var(--tabard-color-surface-2, rgb(45, 58, 81)); border-color: var(--tabard-color-primary, rgb(116, 166, 223)); }
.resident-graph .mere-view-main > [role=status] { padding-inline: 8px; }
.resident-graph-detail { box-sizing: border-box; padding: 6px 8px; height: 104px; overflow: auto; }
.resident-graph-detail h3, .resident-graph-detail p { margin: 0 0 4px; overflow-wrap: anywhere; }
.resident-graph .mere-view-session, .resident-graph .mere-view-archive { padding: 4px; }
.resident-graph .mere-view-notice { color: inherit; }
";

/// Snapshot of the currently focused record in an external `MereView` pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExternalRecordSnapshot {
    pub(crate) kind_label: &'static str,
    pub(crate) graph_title: String,
    pub(crate) status: String,
    pub(crate) focused_id: Option<String>,
    pub(crate) card: Option<PortableCardV1>,
}

/// Process-local mirror keyed by canonical external pane source key
/// (`"resident:<domain>"` or `"invited"`).
#[derive(Clone, Default)]
pub(crate) struct ExternalRecordMirror {
    entries: Arc<Mutex<HashMap<String, ExternalRecordSnapshot>>>,
}

impl ExternalRecordMirror {
    pub(crate) fn publish(&self, key: &str, snapshot: ExternalRecordSnapshot) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.insert(key.to_string(), snapshot);
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<ExternalRecordSnapshot> {
        self.entries
            .lock()
            .ok()
            .and_then(|entries| entries.get(key).cloned())
    }
}

pub(crate) fn resident_mirror_key(domain: &str) -> String {
    format!("resident:{domain}")
}

pub(crate) const INVITED_MIRROR_KEY: &str = "invited";

pub(crate) fn mirror_key_for_source(source: &PaneSource) -> Option<String> {
    let PaneSource::Fixed(SourceRef::External { schema, payload }) = source else {
        return None;
    };
    if schema.as_str() == super::SOURCE_SCHEMA {
        let domain = payload.payload.get("domain")?.as_str()?;
        return Some(resident_mirror_key(domain));
    }
    if schema.as_str() == crate::graph_coop::guest::SOURCE_SCHEMA {
        return Some(INVITED_MIRROR_KEY.to_string());
    }
    None
}

pub(crate) fn resident_route(domain: &str) -> Result<ostiary::app_admission::AppRouteId, String> {
    if domain.is_empty()
        || !domain
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(
            "Enter a resident graph domain using letters, digits, hyphens or underscores.".into(),
        );
    }
    ostiary::app_admission::AppRouteId::new(format!("mere/{domain}"))
        .map_err(|error| error.to_string())
}

pub(crate) fn status_label(status: &ViewStatus) -> String {
    match status {
        ViewStatus::Ready => "ready".into(),
        ViewStatus::Empty(note) | ViewStatus::Building(note) | ViewStatus::Unavailable(note) => {
            note.message.clone()
        },
    }
}
