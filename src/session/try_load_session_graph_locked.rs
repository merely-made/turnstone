// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

pub(crate) fn try_load_session_graph_locked(
    data_root: &Path,
) -> Result<Option<LoadedSessionGraph>, String> {
    // Pandect's compatibility reader uses exists(); distinguish inspection
    // failure here before it can silently treat an unreadable path as absent.
    crate::session_persistence::require_complete_file(&pandect::node_facets_path(data_root))
        .map_err(|error| format!("canonical facets could not be inspected: {error}"))?;
    let canonical = pandect::load_node_facets(data_root)
        .map_err(|error| format!("canonical facets could not be read: {error}"))?;
    frisket_store::refuse_old_panes(data_root)?;
    crate::scene_state::refuse_old_files(data_root)?;
    crate::session::browser_node_state::refuse_old_file(data_root, canonical.as_ref())?;
    let nil = uuid::Uuid::nil();
    if canonical
        .as_ref()
        .is_some_and(|facets| facets.facets_of(&nil).is_some())
    {
        return Err(crate::old_form::refusal(
            &pandect::node_facets_path(data_root),
            "facets keyed by a nil graph id",
        ));
    }
    let graph_file = data_root.join(session_graph_store::GRAPH_FILE);
    crate::session_persistence::require_complete_file(&graph_file)
        .map_err(|error| format!("session graph replacement is incomplete: {error}"))?;
    let Some(input) = crate::session_graph_file::load_profiled_snapshot(&graph_file)
        .map_err(|error| format!("session graph could not be read: {error}"))?
    else {
        return Ok(None);
    };
    let placement = input.placement;
    let snapshot = &input.snapshot;
    let browser_state = snapshot.nodes.iter().any(|node| {
        node.session_state
            .as_ref()
            .is_some_and(|s| s.scroll_x.is_some() || s.scroll_y.is_some() || s.form_draft.is_some())
    });
    for (old, form) in [
        (browser_state, "browser state inside the graph"),
        (
            snapshot.legacy_node_facet_count() > 0,
            "node metadata columns",
        ),
        (snapshot.legacy_image_count() > 0, "images inside the graph"),
        (
            crate::surface_controls::has_legacy_labels(snapshot),
            "keep, feed, feed-entry or unread as a node tag",
        ),
    ] {
        if old {
            return Err(crate::old_form::refusal(&graph_file, form));
        }
    }
    let mut graph = crate::materialize_snapshot(snapshot, placement)?;
    if let Some(canonical) = canonical {
        // The sidecar is the complete authority, including absent facets.
        graph
            .install_facets(canonical)
            .map_err(|error| format!("canonical graph facets could not be restored: {error}"))?;
    }
    if crate::denizen::denizen_facets::names_its_own_world(&graph) {
        return Err(crate::old_form::refusal(
            &pandect::node_facets_path(data_root),
            "a participant binding that names its own world",
        ));
    }
    Ok(Some(LoadedSessionGraph { graph, placement }))
}
