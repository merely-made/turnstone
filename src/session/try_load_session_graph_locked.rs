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
    crate::session::browser_node_state::refuse_old_file(data_root, canonical.as_ref())?;
    let graph_file = data_root.join(session_graph_store::GRAPH_FILE);
    crate::session_persistence::require_complete_file(&graph_file)
        .map_err(|error| format!("session graph replacement is incomplete: {error}"))?;
    let Some(mut input) = crate::session_graph_file::load_profiled_snapshot(&graph_file)
        .map_err(|error| format!("session graph could not be read: {error}"))?
    else {
        return Ok(None);
    };
    let placement = input.placement;
    let snapshot = &mut input.snapshot;
    let browser_state = snapshot.nodes.iter().filter(|node| {
        node.session_state
            .as_ref()
            .is_some_and(|s| s.scroll_x.is_some() || s.scroll_y.is_some() || s.form_draft.is_some())
    });
    for (count, form) in [
        (browser_state.count(), "browser state inside the graph"),
        (snapshot.legacy_node_facet_count(), "node metadata columns"),
        (snapshot.legacy_image_count(), "images inside the graph"),
    ] {
        if count > 0 {
            return Err(crate::old_form::refusal(&graph_file, form));
        }
    }
    // Validate the untouched source before stripping old controls.
    crate::materialize_snapshot(snapshot, placement)?;
    let legacy_controls = crate::surface_controls::extract_legacy(snapshot);
    let controls_migrated = !legacy_controls.is_empty();
    let mut graph = crate::materialize_snapshot(snapshot, placement)?;
    match canonical {
        Some(canonical) => {
            // The sidecar is the complete authority, including absent facets.
            let mut facets = legacy_controls;
            facets.overlay(canonical);
            graph.install_facets(facets).map_err(|error| {
                format!("canonical graph facets could not be restored: {error}")
            })?;
        },
        None => graph
            .overlay_facets(legacy_controls)
            .map_err(|error| format!("legacy surface controls could not be restored: {error}"))?,
    }
    let before_migration = graph.clone();
    if controls_migrated {
        // Evidence first, and propagate failure so the display runtime cannot
        // overwrite the source later through an automatic ordinary save.
        pandect::save_node_facets(data_root, graph.facets())
            .map_err(|error| format!("migration facets could not be persisted: {error}"))?;
        athanor::workshop_destination::preserve_graph_operations(&before_migration, &graph)
            .map_err(|error| format!("operation ledger retention refused migration: {error}"))?;
        crate::session_graph_file::save_profiled(&graph_file, &graph, placement)
            .map_err(|error| format!("migrated graph could not be persisted: {error}"))?;
    }
    Ok(Some(LoadedSessionGraph { graph, placement }))
}
