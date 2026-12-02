// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The Roster pane's rows: the graph's node manifest, off graph truth. Rung 5
//! slice D — the second real pane, after Trail.
//!
//! `incipit::roster` is the neutral vocabulary (`NodeRowInput` in, content-bucketed
//! `RosterRow` out, on the P8 pattern). The Roster is the data-view counterpart
//! to the canvas's space-view: every node, sectioned by content type. This host
//! half gathers the inputs from the canvas graph and flattens the rows (a section
//! header, then its nodes) into what the pane renders and a click navigates to.
//! Unlike Trail's neutral `Row`, `RosterRow` carries the url, so no re-attaching.
//!
//! Slice D renders the Nodes tab (the manifest's default). The Links, Graphlets,
//! and Fields tabs `incipit::roster` also models are a follow-on.

use std::collections::{HashMap, HashSet, VecDeque};

use incipit::roster::{
    FieldRowInput, LinkRowInput, NodeRowInput, build_field_rows, build_link_rows, build_node_rows,
};

use crate::app::App;
use crate::content::NodeContent;

/// How the pane renders a row and what a click on it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RosterRowAction {
    /// A content-type section header ("Web page", "Image", ...). Inert.
    Header,
    /// A node row; a click navigates to its url (through `Action::OpenAddress`).
    Node(String),
}

/// One Roster row: display text, the affordance behind it, and whether it is the
/// selected node (rendered highlighted).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterViewRow {
    pub text: String,
    pub action: RosterRowAction,
    pub selected: bool,
}

/// Gather the Roster's Nodes rows from the canvas graph: every node, sectioned
/// by content type, the focused node marked selected and any live node marked
/// open. Pure over the app's read-only graph.
pub fn roster_rows(app: &App) -> Vec<RosterViewRow> {
    let graph = app.graph_runtimes.graph();
    let focused = app.graph_runtimes.focused_member();

    let inputs: Vec<NodeRowInput> = graph
        .nodes()
        .map(|(key, node)| NodeRowInput {
            member: node.id,
            title: graph.node_display_label(key),
            url: node.url().to_string(),
            content_type: node.media_type.clone(),
            tags: crate::content_tags::content_tags(graph, key)
                .into_iter()
                .collect(),
            selected: focused == Some(node.id),
            open: matches!(app.content.get(node.id), Some(NodeContent::Live)),
        })
        .collect();

    // Flatten: build_node_rows buckets by content type and stamps the first row
    // of each bucket with a section header. Emit the header as its own inert row,
    // then the node row.
    let mut out = Vec::new();
    for row in build_node_rows(inputs) {
        if let Some(header) = row.section_header {
            out.push(RosterViewRow {
                text: header,
                action: RosterRowAction::Header,
                selected: false,
            });
        }
        out.push(RosterViewRow {
            text: row.title,
            action: RosterRowAction::Node(row.url),
            selected: row.selected,
        });
    }
    out
}

/// One flat node row for the cambium `data_grid` (rung 5 slice D toolkit
/// adoption). The grid is columned, not sectioned — the content-type buckets
/// `roster_rows` renders as headers become a grid column instead — so this drops
/// the section headers and keeps the node's fields per column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterGridRow {
    pub member: uuid::Uuid,
    pub title: String,
    pub kind: String,
    pub url: String,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RosterGraphSource {
    pub(crate) id: crate::panes::GraphId,
    pub(crate) revision: u64,
    pub(crate) content_revision: u64,
}

/// Gather the Roster's node rows as flat grid rows (no section headers), for the
/// cambium `data_grid`. Same graph-truth gather and `build_node_rows` sort as
/// `roster_rows`; only the shaping differs.
pub fn roster_grid_rows(app: &App) -> Vec<RosterGridRow> {
    roster_grid_rows_for_context(
        app,
        app.focused_graph_pane()
            .and_then(|pane| app.graph_for_pane(pane))
            .and_then(|graph| app.graph_runtimes.canvas(graph)),
        app.focused_graph_pane()
            .and_then(|pane| app.graph_pane_focused_member(pane)),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterLinkGridRow {
    pub from_title: String,
    pub relation: String,
    pub to_title: String,
    pub to_url: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterGraphletGridRow {
    pub label: String,
    pub members: usize,
    pub scope: String,
    pub lead_url: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RosterFieldGridRow {
    pub name: String,
    pub rule: String,
    pub extent: String,
    pub hidden: bool,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RosterPaneData {
    pub(crate) source: Option<RosterGraphSource>,
    pub(crate) rows: Vec<RosterGridRow>,
    pub(crate) links: Vec<RosterLinkGridRow>,
    pub(crate) graphlets: Vec<RosterGraphletGridRow>,
    pub(crate) fields: Vec<RosterFieldGridRow>,
}

/// Gather all Roster tab datasets (`Nodes`, `Links`, `Graphlets`, `Fields`) from
/// an explicit published graph/member context (synthesis plan P4).
pub(crate) fn roster_data_for_pane(app: &App, pane: crate::panes::PaneId) -> RosterPaneData {
    let context = app.follower_context(pane);
    let graph_id = context.and_then(|context| context.graph).or_else(|| {
        (!app.has_pane_binding(pane))
            .then(|| app.graph_for_pane(pane))
            .flatten()
    });
    let graph = graph_id.and_then(|id| app.graph_runtimes.canvas(id).map(|canvas| (id, canvas)));
    let focused = context.and_then(|context| context.member).or_else(|| {
        (!app.has_pane_binding(pane))
            .then(|| app.graph_pane_focused_member(pane))
            .flatten()
    });
    let source = graph.map(|(id, canvas)| RosterGraphSource {
        id,
        revision: canvas.graph().revision(),
        content_revision: canvas.graph().content_revision(),
    });
    let canvas = graph.map(|(_, canvas)| canvas);
    RosterPaneData {
        source,
        rows: roster_grid_rows_for_context(app, canvas, focused),
        links: roster_links_for_context(canvas, focused),
        graphlets: roster_graphlets_for_context(canvas, focused),
        fields: roster_fields_for_context(canvas),
    }
}

/// Gather rows from an explicit published graph/member context. A follower
/// pane supplies its own source through `App::follower_context`; this helper
/// never reads the graph pool's active compatibility cursor.
pub(crate) fn roster_grid_rows_for_pane(
    app: &App,
    pane: crate::panes::PaneId,
) -> (Option<RosterGraphSource>, Vec<RosterGridRow>) {
    let data = roster_data_for_pane(app, pane);
    (data.source, data.rows)
}

fn roster_grid_rows_for_context(
    app: &App,
    canvas: Option<&cartography::canvas::Canvas>,
    focused: Option<uuid::Uuid>,
) -> Vec<RosterGridRow> {
    let Some(canvas) = canvas else {
        return Vec::new();
    };
    let graph = canvas.graph();
    let inputs: Vec<NodeRowInput> = graph
        .nodes()
        .map(|(key, node)| NodeRowInput {
            member: node.id,
            title: graph.node_display_label(key),
            url: node.url().to_string(),
            content_type: node.media_type.clone(),
            tags: crate::content_tags::content_tags(graph, key)
                .into_iter()
                .collect(),
            selected: focused == Some(node.id),
            open: matches!(app.content.get(node.id), Some(NodeContent::Live)),
        })
        .collect();
    build_node_rows(inputs)
        .into_iter()
        .map(|r| RosterGridRow {
            member: r.member,
            title: r.title,
            kind: r.content_type.unwrap_or_else(|| "—".to_string()),
            url: r.url,
            selected: r.selected,
        })
        .collect()
}

fn roster_links_for_context(
    canvas: Option<&cartography::canvas::Canvas>,
    focused: Option<uuid::Uuid>,
) -> Vec<RosterLinkGridRow> {
    let Some(canvas) = canvas else {
        return Vec::new();
    };
    let graph = canvas.graph();
    let mut inputs = Vec::new();
    for (from_key, from_node) in graph.nodes() {
        let source_title = graph.node_display_label(from_key);
        let source_url = from_node.url().to_string();
        for (to_key, _, relation) in graph.projected_outgoing_relations(from_key) {
            let Some(to_node) = graph.get_node(to_key) else {
                continue;
            };
            let target_title = graph.node_display_label(to_key);
            let target_url = to_node.url().to_string();
            let selected = focused == Some(from_node.id) || focused == Some(to_node.id);
            for statement in relation.payload().held_assertions() {
                inputs.push(LinkRowInput {
                    from: from_node.id,
                    to: to_node.id,
                    assertion_id: statement.statement_id.clone(),
                    source_title: source_title.clone(),
                    source_url: source_url.clone(),
                    target_title: target_title.clone(),
                    target_url: target_url.clone(),
                    kind: kernel::graph::RelationTerm::predicate(&statement.predicate),
                    source_label: statement.label.clone(),
                    editable: false,
                    selected,
                });
            }
        }
    }
    build_link_rows(inputs)
        .into_iter()
        .map(|row| RosterLinkGridRow {
            from_title: row.source_title,
            relation: row.kind_label,
            to_title: row.target_title,
            to_url: row.target_url,
            selected: row.selected,
        })
        .collect()
}

fn roster_graphlets_for_context(
    canvas: Option<&cartography::canvas::Canvas>,
    focused: Option<uuid::Uuid>,
) -> Vec<RosterGraphletGridRow> {
    let Some(canvas) = canvas else {
        return Vec::new();
    };
    let graph = canvas.graph();
    let mut adjacency: HashMap<kernel::graph::NodeKey, Vec<kernel::graph::NodeKey>> =
        HashMap::new();
    let mut keys: Vec<kernel::graph::NodeKey> = Vec::new();
    for (key, _) in graph.nodes() {
        keys.push(key);
        adjacency.entry(key).or_default();
        for (to_key, _, _) in graph.projected_outgoing_relations(key) {
            if to_key == key {
                continue;
            }
            adjacency.entry(key).or_default().push(to_key);
            adjacency.entry(to_key).or_default().push(key);
        }
    }
    keys.sort_by_key(|key| graph.get_node(*key).map(|n| n.id));
    let mut visited = HashSet::new();
    let mut out = Vec::new();
    for start in keys {
        if !visited.insert(start) {
            continue;
        }
        let mut queue = VecDeque::from([start]);
        let mut component = Vec::new();
        while let Some(key) = queue.pop_front() {
            component.push(key);
            if let Some(neighbors) = adjacency.get(&key) {
                for &next in neighbors {
                    if visited.insert(next) {
                        queue.push_back(next);
                    }
                }
            }
        }
        if component.len() < 2 {
            continue;
        }
        component.sort_by_key(|key| graph.node_display_label(*key).to_lowercase());
        let lead_key = component[0];
        let lead_label = graph.node_display_label(lead_key);
        let lead_url = graph
            .get_node(lead_key)
            .map(|n| n.url().to_string())
            .unwrap_or_default();
        let selected = focused.is_some_and(|id| {
            component
                .iter()
                .any(|key| graph.get_node(*key).is_some_and(|n| n.id == id))
        });
        out.push(RosterGraphletGridRow {
            label: format!("{lead_label} cluster"),
            members: component.len(),
            scope: "Connected".into(),
            lead_url,
            selected,
        });
    }
    out.sort_by(|a, b| b.members.cmp(&a.members).then_with(|| a.label.cmp(&b.label)));
    out
}

fn roster_fields_for_context(
    canvas: Option<&cartography::canvas::Canvas>,
) -> Vec<RosterFieldGridRow> {
    let Some(canvas) = canvas else {
        return Vec::new();
    };
    let inputs = graphshell_host::field_inspection::field_roster(canvas.graph())
        .into_iter()
        .map(|field| FieldRowInput {
            id: field.id,
            name: field.name.clone(),
            definition: field.definition.clone(),
            extent: field.extent.clone(),
            hidden: !field.is_active(),
            selected: false,
            strength: 1.0,
        })
        .collect();
    build_field_rows(inputs)
        .into_iter()
        .map(|row| RosterFieldGridRow {
            name: row.name,
            rule: row.rule_label,
            extent: row.extent_label,
            hidden: row.hidden,
            selected: row.selected,
        })
        .collect()
}
