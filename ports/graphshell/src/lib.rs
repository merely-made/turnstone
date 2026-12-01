// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Graphshell's presentation host.
//!
//! G1 adds a native semantic view over the portable client state. Networking,
//! product models, and source authority remain injected at the edge.

#[cfg(all(feature = "alembic-workshop", not(target_arch = "wasm32")))]
pub mod alembic_workshop;

#[cfg(feature = "editable-blocks")]
pub mod block_editing;
#[cfg(feature = "editable-blocks")]
pub mod block_pane;
pub mod bound_actions;
#[cfg(feature = "sheet-theme")]
pub mod sheet_theme;
#[cfg(any(feature = "native", feature = "alembic-workshop-private"))]
pub use graphshell_door::declaration;

// pandect's kernel-specialised loads over this crate's graph, through their
// `_with` twins (engine split D254, D257).
#[cfg(feature = "web")]
pub(crate) fn decode_profiled_codicil(
    bytes: &[u8],
) -> Result<
    pandect::product_codicil::ProfiledProductCodicil<kernel::graph::Graph>,
    pandect::product_codicil::InvalidCodicil,
> {
    pandect::product_codicil::decode_profiled_codicil_with(bytes)
}

#[cfg(feature = "web")]
pub(crate) fn materialize_snapshot(
    snapshot: &kernel::persistence::GraphSnapshot,
    placement: Option<pandect::graph_placement::PlacementProfile>,
) -> Result<kernel::graph::Graph, String> {
    pandect::graph_placement::materialize_snapshot_with(snapshot, placement)
}

#[cfg(feature = "web")]
pub(crate) fn profiled_codicil_graph(
    snapshot: kernel::persistence::GraphSnapshot,
    facets: pandect::NodeFacetStore,
    placement: Option<pandect::graph_placement::PlacementProfile>,
) -> Result<kernel::graph::Graph, pandect::product_codicil::InvalidCodicil> {
    pandect::product_codicil::profiled_codicil_graph_with(snapshot, facets, placement)
}

// pandect's graph-generic types over this crate's graph, one alias each (engine split D244).
#[cfg(feature = "web")]
pub(crate) type Kept = pandect::Kept<kernel::graph::Graph>;
#[cfg(feature = "web")]
pub(crate) type MereSessions<B> = pandect::MereSessions<B, kernel::graph::Graph>;
#[cfg(feature = "web")]
pub(crate) type ProductCodicilV3 = pandect::product_codicil::ProductCodicilV3<kernel::graph::Graph>;
#[cfg(feature = "web")]
pub(crate) type ProfiledProductCodicil =
    pandect::product_codicil::ProfiledProductCodicil<kernel::graph::Graph>;

#[cfg(feature = "goal-surface")]
pub mod goal_surface;
#[cfg(feature = "moot-resources")]
pub mod moot_resources;
#[cfg(feature = "query-views")]
pub mod query_views;
#[cfg(feature = "retained-content")]
pub mod retained_content;

#[cfg(feature = "link-inspection")]
pub use graphshell_host::access_inspection;
#[cfg(feature = "web")]
pub mod app;
#[cfg(feature = "web")]
pub mod appearance;
#[cfg(feature = "web")]
pub mod browser_storage;
#[cfg(feature = "web")]
#[cfg(test)]
mod canvas_physics_tests;
#[cfg(feature = "web")]
pub mod canvas_reader;
#[cfg(feature = "applets")]
pub mod capsule_applet;
#[cfg(feature = "web")]
pub mod capture;
#[cfg(all(test, feature = "web"))]
mod capture_resources;
#[cfg(all(test, feature = "web", feature = "goal-surface"))]
mod kept_text_tests;
#[cfg(feature = "web")]
pub mod command_invocation;
#[cfg(feature = "workspace-editor")]
pub mod comms_open;
#[cfg(any(feature = "native", feature = "web"))]
pub mod distillery_w1;
#[cfg(feature = "web")]
pub mod field_inspection;
#[cfg(feature = "web")]
pub mod follower_edit;
#[cfg(feature = "workspace-editor")]
pub mod forme_workspace;
#[cfg(feature = "web")]
pub mod frame_budget;
#[cfg(feature = "web")]
pub mod host_dataset_view;
#[cfg(feature = "web")]
pub mod host_history_view;
#[cfg(feature = "web")]
pub mod host_presenter;
#[cfg(feature = "link-inspection")]
pub use graphshell_host::link_inspection;
#[cfg(feature = "web")]
pub mod local_edit;
#[cfg(feature = "web")]
pub mod local_intake;
#[cfg(feature = "web")]
pub mod local_locations;
#[cfg(feature = "web")]
pub mod local_profile;
#[cfg(any(feature = "native", feature = "web"))]
pub mod local_projection;
#[cfg(feature = "web")]
pub mod local_scene;
#[cfg(feature = "alembic-workshop")]
pub mod mere_host_alembic;
#[cfg(feature = "web")]
pub mod node_presentation;
#[cfg(feature = "web")]
pub mod pane_source;
// Scene-spec cases of the personal graph record, which need the canvas
// (pandect::personal_sync cannot name it: pictograph depends on pandect).
#[cfg(all(test, feature = "personal-sync", not(target_arch = "wasm32")))]
mod personal_sync_scene_tests;
#[cfg(feature = "web")]
pub mod presentation_binding;
#[cfg(feature = "workspace-editor")]
pub mod presentation_store;
#[cfg(feature = "web")]
pub mod product;
#[cfg(feature = "web")]
pub mod promoted_links;
#[cfg(feature = "web")]
pub mod responsive_links;
#[cfg(feature = "web")]
pub mod retained_policy;
#[cfg(feature = "web")]
pub mod speed_bar;
#[cfg(feature = "web")]
pub mod viewer_commands;

#[cfg(any(feature = "native", feature = "web"))]
pub mod practice_disclosure;
#[cfg(any(feature = "native", feature = "web"))]
pub mod practice_workspace;
#[cfg(any(feature = "native", feature = "web"))]
pub mod projection_compare;
#[cfg(any(feature = "native", feature = "web"))]
pub mod projection_compile;
#[cfg(all(feature = "web", feature = "physics-engine"))]
pub mod projection_dynamics_compare;
#[cfg(all(feature = "web", feature = "physics-engine"))]
pub mod projection_dynamics_receipt;
#[cfg(any(feature = "native", feature = "web"))]
pub mod projection_save;
#[cfg(feature = "web")]
pub mod transfer;
#[cfg(feature = "web")]
pub mod transfer_endpoint;
#[cfg(all(feature = "webrtc-browser", target_arch = "wasm32"))]
pub mod webrtc_browser;

/// Graph browser policy shared by the product projections.
#[cfg(feature = "web")]
pub mod scope_policy;
