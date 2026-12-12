// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Turnstone's pane model: a savable tree of resizable panes, projected into a
//! uxtree subtree.
//!
//! **Was the `frisket` crate; folded in here 2026-07-25.** Two reasons. It had
//! exactly one consumer, so it wanted no package identity: a crate buys
//! compile-enforced boundaries and costs version drift, patch tables, and a name
//! to defend, while a module costs nothing. And the name went to
//! `cambium::frisket`, the family's shared pane *frame*, so keeping it on a
//! turnstone crate would have collided with a component turnstone consumes.
//!
//! The tiled runtime now adopts `workbench::Workspace`, with opaque host pane
//! payloads held beside it by stable identity. Binary nodes remain readable
//! for saved layouts and existing leaf-admission calls. Frisket draws the
//! shared outer frame; pane bodies retain their existing surface owners in
//! this A4 draft. The A5 blueprint float path remains a separate adoption gate.
//!
use serde::{Deserialize, Serialize};

mod blueprint;
mod drawer_presentation;
mod drawer_width;
mod layout;
mod legacy_bridge;
mod projection;
mod registry;
mod retired_panes;
mod workspace;
pub(crate) mod workspace_blueprint;
pub(crate) mod workspace_bridge;
mod workspace_store;

/// The frame-sidecar persistence (`frame.json` beside `graph.json`), moved
/// here from `pandect::frisket_store` at meerkat's deletion. Native
/// only (the `fs` path), so the crate stays wasm-clean.
#[cfg(not(target_arch = "wasm32"))]
pub mod store;

/// Tear-out gesture payload types (leaf/branch/fork), moved here with the
/// pane model — they name [`PaneId`], so they are pane vocabulary. The
/// gestures themselves land over the forest dom.
pub mod tearout;

#[cfg(test)]
mod blueprint_tests;
#[cfg(test)]
mod tests;

pub use blueprint::*;
pub use drawer_presentation::{
    ACTIVITY_RAIL_WIDTH, DRAWER_WIDTH, DRAWER_WIDTH_RANGE, DrawerDivider, DrawerFrame, DrawerSettings,
    DrawerState, STAGE_FLOOR, STAGE_FLOOR_RANGE, dock_shares, drawer_presentation, drawer_state,
    drawer_dividers, drawer_overlay_shown, drawer_state_in, drawer_summons, note_drawer_overlay,
    note_drawer_summoned, request_drawer_overlay, take_drawer_overlay_request,
};
pub use drawer_width::{drawer_far_edge, drag_drawer_width, nudge_drawer_width};
pub(crate) use layout::path_for_pane_id;
pub use legacy_bridge::blueprint_from_frisket;
pub(crate) use projection::pane_projection_ids;
pub use projection::{
    project_frisket, project_frisket_with, project_space_blueprint,
    project_space_blueprint_with_float_layer,
};
pub use registry::*;

/// The workspace identity vocabulary this crate binds panes to. Re-exported for
/// convenience: a pane leaf carries a [`GraphId`], and hosts that hold a
/// [`FrisketLayout`] invariably hold graph ids beside it.
pub use incipit::{GraphId, SessionId};

/// Crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Lifecycle stage marker.
pub const STAGE: &str = "pre-alpha";

/// Stable identifier for a saved pane layout.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrisketId(pub String);

impl FrisketId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stable identifier for an individual pane within a layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PaneId(pub u64);

/// Direction of a split between two child panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitAxis {
    /// Children are arranged side-by-side; ratio applies to width.
    Horizontal,
    /// Children are stacked vertically; ratio applies to height.
    Vertical,
}

/// A pane's composition: which named list sections it stacks under its own
/// content, by provider id (`"recent"`, `"removed"`). Empty = the pane's own
/// content fills it (a Gloss is then the base minimap). The host resolves each
/// id against its section registry and ignores ones it does not know, so a
/// config written by a newer build degrades instead of failing.
///
/// This rides the LEAF, so a pane's composition persists with `frame.json`,
/// moves with the pane on tear-out, and differs per lens window — the
/// arrangement-state home the gloss-composite design chose.
///
/// Deliberately NOT Gloss-specific: composition is a property of a pane, not of
/// one pane kind. Any content that can render a section column carries one, so
/// adding a host is a variant gaining this field, not a second mechanism.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneComposition {
    #[serde(default)]
    pub sections: Vec<String>,
    /// Whether this Overview sits in the Utility Drawer instead of on the
    /// Stage (D53). It rides the leaf because the setting only decides where a
    /// new Overview opens: one already open, or saved before the drawer held
    /// Overviews (absent reads false), stays where it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_drawer: bool,
}

/// What a leaf pane shows. Extension point: `Custom` carries a
/// host-defined content kind for content not yet promoted to a
/// dedicated mere-domain module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaneContent {
    Workbench,
    Orrery,
    /// The graph minimap, plus any composed list sections
    /// ([`PaneComposition`]). Carries data like [`PaneContent::Tile`]; a
    /// pre-composition layout (the bare `"Gloss"` string) does not
    /// deserialize and the layout falls back to the default, logged —
    /// the deliberate no-legacy-friction cut, pre-release.
    Gloss(PaneComposition),
    /// The graph's manifest — every primitive (nodes / facets, edges, fields),
    /// examinable. The data-view counterpart to the orrery's space-view (see the
    /// graph-roster + frame-taxonomy design doc).
    Roster,
    /// Selected object details: provenance, trust, parse diagnostics, document
    /// structure, cache state, and lineage for the active graph object.
    Inspector,
    /// Misfin / murm messaging (the `comms` domain).
    Comms,
    /// Memory: short-term (Recent), long-term (Saved), and distilled graph
    /// engrams. The Alembic pane (memory + engrams architecture); window-chrome
    /// (its default scope is all memory, not the active graph).
    Alembic,
    /// The session set as a graph — container nodes with fork lineage; the
    /// switcher's graph view (overmap O1). Window-chrome: it is ABOUT the
    /// session set, not any one graph.
    ///
    /// Composable like the Gloss ([`PaneComposition`]): it renders through the
    /// same swatch pane, so a section column costs it nothing. Note the pane
    /// stays window-chrome while a composed section reads active-graph truth
    /// each frame; that is consistent, because a section gathers from app state
    /// rather than from this leaf's `graph_id`.
    Overmap(PaneComposition),
    /// A registry-owned pane without a legacy payload shape. Its stable,
    /// namespaced kind resolves config, source rules, capabilities, palette
    /// availability, and renderer through [`PaneDefinition`].
    Registered(PaneKindId),
    /// **Pinned tile** — a single specific node's tile rendered without a
    /// workbench strip. Per the pane-UX brief §3 frametree side-by-side
    /// rendering. Carries the node's stable id (the graph member uuid —
    /// petgraph indices shift across removals, so an index here would go
    /// stale in a persisted space); the leaf's `graph_id` scopes it. The
    /// host renders the node's live document session when one is up, else
    /// an honest placeholder.
    Tile(uuid::Uuid),
}

impl PaneContent {
    /// Stable registry id for this legacy leaf payload. A2 replaces this
    /// reverse adapter with `PaneSpec.kind` stored directly on the leaf.
    pub fn kind_id(&self) -> PaneKindId {
        let id = match self {
            PaneContent::Workbench => kind::WORKBENCH,
            PaneContent::Orrery => kind::GRAPH,
            PaneContent::Gloss(_) => kind::GLOSS,
            PaneContent::Roster => kind::ROSTER,
            PaneContent::Inspector => kind::INSPECTOR,
            PaneContent::Comms => kind::COMMS,
            PaneContent::Alembic => kind::ALEMBIC,
            PaneContent::Overmap(_) => kind::OVERMAP,
            PaneContent::Registered(kind) => return kind.clone(),
            PaneContent::Tile(_) => kind::TILE,
        };
        PaneKindId::new(id)
    }

    /// Whether this leaf is a tool of the Utility Drawer: its kind opens there,
    /// or it is an Overview that was opened there (D53).
    pub fn is_drawer_tool(&self) -> bool {
        match self {
            PaneContent::Gloss(cfg) => cfg.in_drawer,
            other => registry::is_utility_drawer_kind(other.kind_id().as_str()),
        }
    }

    /// Compact tag suitable for tracing fields and accessible names.
    /// Human-facing pane names; serialized kind tags remain stable.
    pub fn label(&self) -> &str {
        match self {
            Self::Orrery => "Map",
            Self::Workbench => "Read",
            Self::Inspector => "Inspect",
            Self::Roster => "Roster",
            Self::Comms => "Comms",
            Self::Gloss(_) => "Overview",
            Self::Alembic => "Alembic",
            Self::Overmap(_) => "Overmap",
            Self::Tile(_) => "Document",
            Self::Registered(kind) => registry::BUILTIN_PANES
                .iter()
                .find(|definition| definition.id == kind.as_str())
                .and_then(|definition| match &definition.display_name {
                    std::borrow::Cow::Borrowed(name) => Some(*name),
                    std::borrow::Cow::Owned(_) => None,
                })
                .unwrap_or_else(|| kind.as_str()),
        }
    }

    /// Human-facing label across both built-in and runtime-contributed pane kinds.
    pub fn display_label(&self) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Registered(kind) => {
                let builtin = self.label();
                if builtin != kind.as_str() {
                    std::borrow::Cow::Borrowed(builtin)
                } else {
                    pane_definition(kind.as_str()).map_or(
                        std::borrow::Cow::Borrowed(builtin),
                        |definition| std::borrow::Cow::Owned(definition.display_name.to_string()),
                    )
                }
            },
            _ => std::borrow::Cow::Borrowed(self.label()),
        }
    }
    pub fn tag(&self) -> &str {
        match self {
            PaneContent::Workbench => "workbench",
            PaneContent::Orrery => "orrery",
            PaneContent::Gloss(_) => "gloss",
            PaneContent::Roster => "roster",
            PaneContent::Inspector => "inspector",
            PaneContent::Comms => "comms",
            PaneContent::Alembic => "alembic",
            PaneContent::Overmap(_) => "overmap",
            PaneContent::Registered(kind) => kind.as_str(),
            PaneContent::Tile(_) => "tile",
        }
    }

    /// This pane's composed sections, when its content can host them. THE
    /// place that answers "does this pane compose?", so gaining a host is a
    /// variant listed here rather than another match spread through the host.
    pub fn composition(&self) -> Option<&PaneComposition> {
        match self {
            PaneContent::Gloss(cfg) | PaneContent::Overmap(cfg) => Some(cfg),
            _ => None,
        }
    }

    pub(crate) fn uses_gloss_renderer(&self) -> bool {
        match self {
            Self::Gloss(_) => true,
            Self::Registered(id) => pane_definition(id.as_str())
                .is_some_and(|definition| definition.renderer == PaneRenderer::Gloss),
            _ => false,
        }
    }

    /// The same, for editing a leaf's composition in place (add / remove /
    /// reorder all land here).
    pub fn composition_mut(&mut self) -> Option<&mut PaneComposition> {
        match self {
            PaneContent::Gloss(cfg) | PaneContent::Overmap(cfg) => Some(cfg),
            _ => None,
        }
    }

    /// Whether this pane renders the window's **active graph** (and so re-sources
    /// when the active graph changes), versus window-chrome that is graph-independent.
    ///
    /// Graph-bound panes show the graph or its objects — the orrery's space-view,
    /// the roster's data-view, the gloss minimap, a node Inspector, the workbench's
    /// node tiles. Window-chrome panes are about the *window / system*, not any one
    /// graph: Comms messaging and application settings. On a multi-graph switch the host re-points graph-bound leaves to
    /// the new active graph (see [`FrisketLayout::retag_graph_bound`]) and leaves
    /// window-chrome untouched. (Multi-graph MG5; the model-B re-sourcing policy.)
    pub fn follows_active_graph(&self) -> bool {
        match self {
            PaneContent::Orrery
            | PaneContent::Workbench
            | PaneContent::Gloss(_)
            | PaneContent::Roster
            | PaneContent::Inspector
            | PaneContent::Tile(_) => true,
            // Registered graph consumers use the same source declaration
            // as their registry entry. App/settings/external providers stay
            // independent; Arrange must bind on summon and follow retagging.
            PaneContent::Registered(kind) => {
                pane_definition(kind.as_str()).is_some_and(|definition| {
                    definition
                        .source_shape
                        .fixed
                        .contains(&FixedSourceKind::Graph)
                })
            },
            PaneContent::Comms | PaneContent::Alembic | PaneContent::Overmap(_) => false,
        }
    }
}

/// One node in the layout tree: either a split (two children at a
/// given axis + ratio) or a leaf (one pane showing a content kind
/// bound to a graph).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PaneNode {
    /// Canonical shared tiled/float topology; other variants are legacy input.
    Workspace(Box<workspace_bridge::OuterWorkspace>),
    Split {
        axis: SplitAxis,
        /// Fraction of the parent occupied by `first`; `second` takes
        /// `1.0 - ratio`. Clamped by consumers to a sane minimum.
        ratio: f32,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
    Leaf {
        pane_id: PaneId,
        content: PaneContent,
        /// Which graph this panel renders. The host resolves the
        /// `GraphId` against its `GraphRegistry` to get the live
        /// `Entity<Graph>`. Multiple leaves carrying the same
        /// `graph_id` share a graph; differing IDs in one frame =
        /// multi-graph window.
        ///
        /// `#[serde(default)]` allows pre-`graph_id` layouts saved
        /// to disk to deserialize — they come back as a nil UUID,
        /// which the host stamps with the window's primary graph
        /// on load.
        #[serde(default)]
        graph_id: GraphId,
    },
}

/// One step into a [`PaneNode::Split`] when walking the layout tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SplitChoice {
    /// A child of an N-ary shared split beyond the old binary vocabulary.
    Child(usize),
    First,
    Second,
}

/// Path through the layout tree to a specific split, expressed as
/// `First`/`Second` choices at each branch. Empty path = root.
pub type SplitPath = Vec<SplitChoice>;

/// A complete frame: identity, label, and the layout tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrisketLayout {
    pub id: FrisketId,
    pub label: String,
    pub root: PaneNode,
}

impl Default for FrisketLayout {
    /// A single Orrery pane bound to the nil (unbound) graph — a placeholder the
    /// host overwrites with the real content frame at startup. It exists so
    /// per-window state can hold a `FrisketLayout` by value (the host carve uses
    /// `Default` + assignment). (Multi-window plan.)
    fn default() -> Self {
        FrisketLayout {
            id: FrisketId::new("content"),
            label: "content".to_string(),
            root: PaneNode::Workspace(Box::new(workspace_bridge::OuterWorkspace::single(
                0,
                "Orrery".into(),
                (PaneContent::Orrery, GraphId::nil()),
            ))),
        }
    }
}

/// Where to insert a new leaf relative to an existing leaf at a
/// `SplitPath`. Used by [`FrisketLayout::summon_leaf`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertSide {
    /// New leaf goes left of the existing leaf (horizontal split).
    Left,
    /// New leaf goes right of the existing leaf.
    Right,
    /// New leaf goes above the existing leaf (vertical split).
    Above,
    /// New leaf goes below the existing leaf.
    Below,
}

impl InsertSide {
    pub(crate) fn split_axis(self) -> SplitAxis {
        match self {
            Self::Left | Self::Right => SplitAxis::Horizontal,
            Self::Above | Self::Below => SplitAxis::Vertical,
        }
    }

    /// True when the new leaf goes in `first` position (left / above);
    /// false when it goes in `second` (right / below).
    pub(crate) fn new_is_first(self) -> bool {
        matches!(self, Self::Left | Self::Above)
    }
}
