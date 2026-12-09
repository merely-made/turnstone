// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A node's access facet (`graphshell.access-history/v1`): the visits to that
//! node, the copy of access history that rides the session graph into sync.

use incipit_session::access::{
    AccessObservation, AccessRecord, access_history, record_observation_at,
};
use uuid::Uuid;

fn observation(record: &AccessRecord) -> AccessObservation {
    AccessObservation {
        record_id: record.record_id,
        action: record.action,
        persona: record.persona.clone(),
        device: record.device.clone(),
        application: record.application.clone(),
        handler: record.handler.clone(),
        at_ms: record.at_ms,
        dwell_ms: record.dwell_ms,
        referring_container_id: record.referring_container_id,
        referring_address: record.referring_address.clone(),
        transition: record.transition,
        capture_source: record.capture_source.clone(),
        source_event_id: record.source_event_id.clone(),
        privacy: record.privacy,
    }
}

/// Append a visit to `node`'s facet, keeping the address that was visited.
/// True when the record was added; a record id already there is not added
/// twice.
pub(crate) fn append(
    app: &mut crate::app::App,
    node: Uuid,
    record: &AccessRecord,
) -> Result<bool, String> {
    let graph = app
        .graph_runtimes
        .graph_containing_member(node)
        .ok_or("the visit's node is in no graph")?;
    let canvas = app
        .graph_runtimes
        .canvas_mut(graph)
        .ok_or("the visit's graph is not open")?;
    append_to_canvas(canvas, node, record)
}

pub(crate) fn append_to_canvas(
    canvas: &mut cartography::canvas::Canvas,
    node: Uuid,
    record: &AccessRecord,
) -> Result<bool, String> {
    let mut result = Err("the node's facet edit did not run".to_string());
    canvas.ingest_graph(|graph| {
        let Some((key, _)) = graph.get_node_by_id(node) else {
            result = Err("the visit's node is gone".to_string());
            return false;
        };
        result = record_observation_at(graph, key, &observation(record), &record.address)
            .map(|(_, added)| added)
            .map_err(|error| error.to_string());
        matches!(result, Ok(true))
    });
    result
}

/// Every access record the open graphs' node facets hold, for copying into the
/// history store at session open: a visit that synced in from another device
/// is in a facet and not yet in the store.
pub(crate) fn facet_records(app: &crate::app::App) -> Vec<AccessRecord> {
    let mut records = Vec::new();
    for runtime in app.graph_runtimes.iter() {
        let graph = runtime.canvas.graph();
        for (key, _) in graph.nodes() {
            if let Ok(history) = access_history(graph, key) {
                records.extend(history.records);
            }
        }
    }
    records
}
