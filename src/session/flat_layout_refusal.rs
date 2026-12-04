// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// The refusal for a session saved at the root itself, if one is there. It
/// keeps no other session from opening or starting.
pub fn flat_layout_refusal(data_root: &Path) -> Option<String> {
    let graph = data_root.join(session_graph_store::GRAPH_FILE);
    graph
        .exists()
        .then(|| crate::old_form::refusal(&graph, "a session outside sessions/"))
}
