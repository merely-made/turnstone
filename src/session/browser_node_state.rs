// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Per-node browser state: what the *browser* knows about a node (scroll,
//! form draft, viewer override, compat mode, live content, page zoom), keyed by
//! the node's stable UUID. A browser engine id never becomes a graph-library
//! fact. It persists as `web.*` facets ([`super::web_facets`]); the
//! `browser_nodes.json` that held it before is refused by name.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Where this state was kept before the `web.*` facets.
const OLD_FILE: &str = "browser_nodes.json";

/// Browser-runtime state for one node. Everything here is the
/// browser's business: the graph stays correct if this document is
/// deleted (a fresh visit re-derives or defaults each field).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BrowserNodeState {
    /// Last known scroll offset for higher-fidelity cold restore.
    #[serde(default)]
    pub scroll: Option<(f32, f32)>,
    /// Best-effort form draft payload (feature-guarded by caller policy).
    #[serde(default)]
    pub form_draft: Option<String>,
    /// User-set viewer override that takes precedence over MIME/address
    /// based selection. `None` means automatic viewer selection.
    #[serde(default)]
    pub viewer_override: Option<String>,
    /// Per-node compatibility mode: route web-managed content through the
    /// platform WebView regardless of the app-level default web backend.
    #[serde(default)]
    pub compat_mode: bool,
    /// Whether the node's live content was ON at save — the browser's
    /// handling of the node, so a restart respawns its session (turnstone's
    /// rung-6 content-state restore). Additive with a default, so existing
    /// sidecars load unchanged.
    #[serde(default)]
    pub content_on: bool,
    /// Requested page-zoom scale for the node (`1.0` = 100%) — a document
    /// scale, distinct from UI zoom and from the canvas camera zoom. The
    /// owning engine applies its own quantization and bounds; the effective
    /// applied value is engine business and is never stored here. `None`
    /// means the node has never had zoom set (default scale).
    #[serde(default)]
    pub page_scale: Option<f32>,
}

impl BrowserNodeState {
    /// True when nothing here is worth persisting; the save path prunes
    /// empty entries so the document only names nodes with real state.
    pub fn is_empty(&self) -> bool {
        self.scroll.is_none()
            && self.form_draft.is_none()
            && self.viewer_override.is_none()
            && !self.compat_mode
            && !self.content_on
            && self.page_scale.is_none()
    }
}

/// The live sidecar map the host holds, keyed by stable node UUID.
/// `BTreeMap` for deterministic JSON output (stable diffs).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BrowserNodeStates {
    #[serde(default)]
    pub nodes: BTreeMap<Uuid, BrowserNodeState>,
    /// Projection of web.origin_viewer on origin subjects, scoped like the
    /// rest of the session's web facets. Never keyed by a page UUID or host.
    #[serde(default)]
    pub(crate) origin_viewers: BTreeMap<String, String>,
}

impl BrowserNodeStates {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shared read access; absent nodes read as no browser state.
    pub fn get(&self, node_id: Uuid) -> Option<&BrowserNodeState> {
        self.nodes.get(&node_id)
    }

    /// Mutable access, creating the entry on first write.
    pub fn entry(&mut self, node_id: Uuid) -> &mut BrowserNodeState {
        self.nodes.entry(node_id).or_default()
    }

    /// Drop a node's browser state (node removed from the graph, or
    /// forgotten under memory policy).
    pub fn remove(&mut self, node_id: Uuid) -> Option<BrowserNodeState> {
        self.nodes.remove(&node_id)
    }

    /// True when no node carries persistable state.
    pub fn is_empty(&self) -> bool {
        self.origin_viewers.is_empty() && self.nodes.values().all(BrowserNodeState::is_empty)
    }
}

/// Refuse a `browser_nodes.json` whose state never reached `facets`. An old
/// build left the file beside the facets it wrote, so one beside `web.*` facets
/// is spent.
pub(super) fn refuse_old_file(
    session_dir: &Path,
    facets: Option<&pandect::NodeFacetStore>,
) -> Result<(), String> {
    let path = session_dir.join(OLD_FILE);
    if !path.exists()
        || facets.is_some_and(|facets| !super::web_facets::read_web_states(facets).is_empty())
    {
        return Ok(());
    }
    let empty = fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|saved| {
            saved["nodes"]
                .as_object()
                .is_some_and(|nodes| nodes.is_empty())
        });
    if empty {
        return Ok(());
    }
    Err(crate::old_form::refusal(
        &path,
        "browser state outside facets.json",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_node_reads_as_no_state() {
        let mut states = BrowserNodeStates::new();
        states.entry(Uuid::from_u128(0xa)).compat_mode = true;
        assert!(states.get(Uuid::from_u128(0xdead)).is_none());
    }
}
