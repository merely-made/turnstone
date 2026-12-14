// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Turnstone application core and desktop host.
//!
//! The library boundary exposes the existing read model, action reducer, and
//! remote projection adapter. Platform handles remain in [`shell`].

// pandect's graph-generic types over this crate's graph, one alias each (engine split D244).

// pandect's kernel-specialised loads over this crate's graph, through their
// `_with` twins (engine split D254, D257).
pub(crate) fn materialize_snapshot(
    snapshot: &kernel::persistence::GraphSnapshot,
    placement: Option<pandect::graph_placement::PlacementProfile>,
) -> Result<kernel::graph::Graph, String> {
    pandect::graph_placement::materialize_snapshot_with(snapshot, placement)
}

pub(crate) type MereSessions<B> = pandect::MereSessions<B, kernel::graph::Graph>;

pub mod a11y;
pub mod action;
#[cfg(feature = "workshop")]
pub mod alembic_workshop;
pub mod app;
mod appearance;
mod arrange_pane;
pub mod ask;
pub mod behaviors;
mod browse;
pub mod browsing_trail;
mod cambium_pane;
pub mod chrome_layout;
mod chrome_view;
#[cfg(not(target_arch = "wasm32"))]
pub mod command_packs;
#[cfg(feature = "wasm")]
mod component;
mod content;
mod content_classes;
mod content_tags;
mod contributed_a11y;
pub mod contributed_surface;
pub mod control_sheets;
pub mod cookie_custody;
mod custody_binding;
mod denizen;
mod engine_enablement;
#[doc(hidden)]
pub mod engine_pack;
pub mod focus_card;
mod forme_context;
mod map_theme;
#[cfg(not(target_arch = "wasm32"))]
pub mod mod_parser;
#[cfg(not(target_arch = "wasm32"))]
pub mod mod_projects;
#[cfg(not(target_arch = "wasm32"))]
mod mod_viewer;
pub mod reading_view;
pub mod scope_navigation;

mod answer_source_contract;
mod authoring_address;
pub mod client_limits;
mod device_receipts_pane;
mod device_receipts_service;
pub mod diagnostic_observations;
#[cfg(feature = "inference")]
pub mod distillery_installed_surface;
pub mod document_find;
mod document_pump;
mod download;
mod feed;
mod frame_a11y;
mod frame_controls;
mod frame_style;
pub mod frame_timing;
mod frozen_projection_pane;
mod gemini_identity;
mod gemini_trust;
mod graph_coop;
mod graph_facets;
pub mod graph_scenes;
mod host_journal;
mod identity;
pub mod identity_inspection;
mod identity_worker;
mod inference_activity;
mod inference_contract;
#[cfg(feature = "inference")]
mod inference_service;
#[cfg(not(feature = "inference"))]
#[path = "disabled/inference_service.rs"]
mod inference_service;
#[cfg(feature = "inference")]
pub mod inference_surface;
#[cfg(not(feature = "inference"))]
#[path = "disabled/inference_surface.rs"]
pub mod inference_surface;
mod inline_pane;
mod inspector_controls;
mod inspector_pane;
mod inspector_view;
#[cfg(feature = "authoring")]
mod knot_authoring;
#[cfg(not(feature = "authoring"))]
#[path = "disabled/knot_authoring.rs"]
mod knot_authoring;
mod kept_copies;
mod surface_search;
mod kept_signature;
mod document_versions;
#[cfg(feature = "authoring")]
mod document_review;
pub mod knot_document_surface;
#[cfg(feature = "authoring")]
mod knot_saved_citations;
pub mod launch;
mod provenance_chip;
pub mod linked_queries;
mod node_view;
pub mod nomadnet;
pub mod observe;
mod old_form;
mod offline;
pub(crate) mod outer_frame;
mod overmap;
mod pane;
pub mod pane_binding;
/// Turnstone's own pane model (was the `frisket` crate; folded in 2026-07-25).
pub mod panes;
mod peer_edition;
mod personae_surface;
pub mod place;
mod place_service;
mod places_pane;
pub mod producer_retention;
#[cfg(feature = "peers")]
mod publish_pane;
#[cfg(not(feature = "peers"))]
#[path = "disabled/publish_pane.rs"]
mod publish_pane;
#[cfg(feature = "peers")]
mod publish_service;
#[cfg(not(feature = "peers"))]
#[path = "disabled/publish_service.rs"]
mod publish_service;
pub mod reactive_render;
pub mod reactive_trace;
mod recycle;
pub mod redshank_episode_surface;
pub mod redshank_host;
pub mod relationship_navigation;
pub mod remote_projection;
pub mod research;
pub mod research_compare;
pub(crate) mod research_record_graph;
pub mod research_records;
pub(crate) mod research_records_worker;
mod research_scenario_privacy;
pub mod research_search;
pub mod research_storage;
pub mod resident_admission;
mod resident_graph;
pub mod resident_runs;
#[cfg(test)]
mod resident_runs_tests;
pub mod retained_clip;
mod ring;
mod roster_view;
pub mod saved_sources;
mod scenario;
mod scene_state;
#[cfg(test)]
mod scene_state_tests;
#[cfg(feature = "lua")]
mod script;
mod sections;
mod service_init;
#[cfg(feature = "servo")]
#[path = "shell/servo.rs"]
pub mod servo_host;
mod session;
mod session_graph_file;
mod session_persistence;
mod settings_pane;
pub mod settings_provider;
#[cfg(feature = "peers")]
mod share_reader_pane;
#[cfg(not(feature = "peers"))]
#[path = "disabled/share_reader_pane.rs"]
mod share_reader_pane;
#[cfg(feature = "peers")]
mod share_reader_service;
#[cfg(not(feature = "peers"))]
#[path = "disabled/share_reader_service.rs"]
mod share_reader_service;
pub mod shell;
pub mod shell_services;
#[cfg(feature = "sky")]
pub mod sky_surface;
pub mod source_capture;
mod surface;
mod surface_controls;
mod swatch_pane;
mod trail_memory;
mod transcript_pane;
mod ui;
mod unavailable_pane;
pub mod user_agent_decision;
pub mod web_policy;
mod window_projection;
#[cfg(not(target_arch = "wasm32"))]
pub mod woodshed_client;
mod workbench_pane;
mod workbench_tiling;
