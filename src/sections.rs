// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! The section-provider registry: named, id-addressable list sections any pane
//! can compose (the gloss-composite design, design_docs/2026-07-20_gloss_
//! composite_pane.md). A provider is a pure `fn(&App) -> Vec<SectionRow>` — the
//! same currency as a swatch [`ProjectionPreset`](crate::swatch_pane::
//! ProjectionPreset)'s `gather`, so a pane pulls presets and sections the same
//! way. That parallel is deliberate: the swatch half's author left it as the
//! seam for this half.
//!
//! Slice 1 (2026-07-22): the providers + display rows, and the Gloss pane
//! renders them below its minimap. A row's activation (click to navigate /
//! recover), the per-frisket-leaf config (which sections a pane shows), and the
//! add/remove UI (the right-click palette scoped to the active pane) are the
//! follow-on slices the design records.

use crate::app::App;

/// What clicking a section row means. Data, like a swatch node's activation:
/// providers declare it and the host lowers it through the spine, so a new
/// provider needs no handler code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionActivate {
    BrowseLinks(crate::swatch_pane::LinkPage),
    /// Navigate to this url (a Recent row).
    Open(String),
    /// Recover this removed node by its ORIGINAL id (a Removed row).
    Recover(uuid::Uuid),
    /// Restore this closed session and switch to it (a Removed session row).
    RecoverSession(crate::panes::SessionId),
}

/// One row of a composed section: its display text plus what a click does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionRow {
    /// Optional producer-scoped identity for read-only inspection semantics.
    /// The display label and row position are not identities.
    pub id: Option<String>,
    pub text: String,
    /// `None` renders an inert row (an empty-state hint).
    pub activate: Option<SectionActivate>,
}

/// A named list-section provider. The stable `id` is what a pane's config
/// addresses (`"recent"`, `"removed"`); `title` is the rendered header;
/// `gather` reads app truth, pure.
#[derive(Clone, Copy)]
pub struct SectionProvider {
    pub id: &'static str,
    pub title: &'static str,
    pub gather: fn(&App) -> Vec<SectionRow>,
}

/// Graph-wide recently-visited urls, newest first (the Overview's Recent
/// section), composable into any pane.
pub const RECENT_SECTION: SectionProvider = SectionProvider {
    id: "recent",
    title: "Recent",
    gather: gather_recent,
};

/// The focused node's own address history, oldest first, once it has gone
/// anywhere (a node with a single address has no history to show). Each row
/// opens that address.
pub const THIS_NODE_SECTION: SectionProvider = SectionProvider {
    id: "this-node",
    title: "This node",
    gather: gather_this_node,
};

/// The recycle bin's removed nodes (records whose node is absent from the
/// graph), then the closed sessions in the manifest trash. A recovered node is
/// present again and derives out.
pub const REMOVED_SECTION: SectionProvider = SectionProvider {
    id: "removed",
    title: "Removed",
    gather: gather_removed,
};

/// The graph's nodes, most-recently-visited first — the Roster's bucket, made
/// composable. This is the design's own example ("a roster bucket beside the
/// minimap"): the section a pane borrows from a pane it is not.
pub const NODES_SECTION: SectionProvider = SectionProvider {
    id: "nodes",
    title: "Nodes",
    gather: gather_nodes,
};

/// Durable downloads, composable beside navigation in Gloss.
pub const DOWNLOADS_SECTION: SectionProvider = SectionProvider {
    id: "downloads",
    title: "Downloads",
    gather: gather_downloads,
};

/// Optional read-only diagnostics beside the operational overview. It is not
/// added to fresh Gloss defaults; section configuration already persists IDs.
pub const DIAGNOSTICS_SECTION: SectionProvider = SectionProvider {
    id: "diagnostics",
    title: "Diagnostics",
    gather: gather_diagnostics,
};

fn gather_diagnostics(app: &App) -> Vec<SectionRow> {
    match &app.diagnostic_inspection {
        Some(Ok(inspection)) => inspection
            .lines
            .iter()
            .map(|line| SectionRow {
                id: Some(line.id.clone()),
                text: line.text.clone(),
                activate: None,
            })
            .collect(),
        Some(Err(error)) => vec![SectionRow {
            id: Some("diagnostics/unavailable".into()),
            text: format!("Diagnostics unavailable: {error}"),
            activate: None,
        }],
        None => vec![SectionRow {
            id: Some("diagnostics/not-sampled".into()),
            text: "Diagnostics not sampled yet".into(),
            activate: None,
        }],
    }
}

/// Every provider, for id lookup (the config resolves an id to its provider).
pub const ALL: &[SectionProvider] = &[
    RECENT_SECTION,
    THIS_NODE_SECTION,
    REMOVED_SECTION,
    NODES_SECTION,
    DOWNLOADS_SECTION,
    DIAGNOSTICS_SECTION,
];

/// The provider with this id, if any.
pub fn by_id(id: &str) -> Option<&'static SectionProvider> {
    ALL.iter().find(|p| p.id == id)
}

/// Resolve a pane config's section ids to providers, in the config's order.
/// An id this build does not know is SKIPPED, not an error: a layout written
/// by a newer build (or one whose provider was retired) degrades to the
/// sections that still exist rather than failing the pane.
pub fn resolve(ids: &[String]) -> Vec<SectionProvider> {
    ids.iter().filter_map(|id| by_id(id).copied()).collect()
}

/// Downloads still being stored, for the navigation bar's indicator.
pub(crate) fn active_downloads(app: &App) -> usize {
    let facet = periplus::FacetId::new(crate::content_classes::DOWNLOAD_FACET);
    let facets = app.graph_runtimes.facets();
    app.graph_runtimes
        .graph()
        .nodes()
        .filter(|(_, node)| {
            facets
                .get(&node.id, &facet)
                .and_then(|record| {
                    record.get("status")?.as_str().map(|status| {
                        status == "storing"
                            || (status == "downloading"
                                && app.content.hosted_downloads.contains(&node.id))
                    })
                })
                .unwrap_or(false)
        })
        .count()
}

/// Durable download custody from graph facets, formerly Steward's projection.
/// Rows remain read-only; custody and completion stay on the product spine.
fn gather_downloads(app: &App) -> Vec<SectionRow> {
    let facet = periplus::FacetId::new(crate::content_classes::DOWNLOAD_FACET);
    let mut rows = app
        .graph_runtimes
        .graph()
        .nodes()
        .filter_map(|(_, node)| {
            let record = app.graph_runtimes.facets().get(&node.id, &facet)?;
            let status = match record.get("status")?.as_str().unwrap_or("unknown") {
                "downloading" if !app.content.hosted_downloads.contains(&node.id) => "interrupted",
                status => status,
            };
            let received_at_ms = record
                .get("received_at_ms")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let bytes = record
                .get("byte_size")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let detail = record
                .get("destination_path")
                .or_else(|| record.get("error"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| node.url());
            let title = if node.title.trim().is_empty() {
                node.url()
            } else {
                node.title.trim()
            };
            Some((
                received_at_ms,
                SectionRow {
                    id: None,
                    text: format!("{title} - {status} - {bytes} bytes - {detail}"),
                    activate: None,
                },
            ))
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|(received_at_ms, _)| std::cmp::Reverse(*received_at_ms));
    rows.into_iter().map(|(_, row)| row).collect()
}

fn gather_recent(app: &App) -> Vec<SectionRow> {
    crate::session::recent_visited_urls(app.graph_runtimes.graph(), 8)
        .into_iter()
        .map(|url| SectionRow {
            id: None,
            text: incipit::trail::short_url(&url),
            activate: Some(SectionActivate::Open(url)),
        })
        .collect()
}

fn gather_nodes(app: &App) -> Vec<SectionRow> {
    let graph = app.graph_runtimes.graph();
    let mut rows: Vec<(std::time::SystemTime, SectionRow)> = graph
        .nodes()
        .map(|(key, node)| {
            let url = node.url().to_string();
            (
                graph
                    .node_last_visited(key)
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH),
                SectionRow {
                    id: None,
                    text: graph.node_display_label(key),
                    activate: Some(SectionActivate::Open(url)),
                },
            )
        })
        .collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    rows.into_iter().take(8).map(|(_, row)| row).collect()
}

fn gather_this_node(app: &App) -> Vec<SectionRow> {
    let graph = app.graph_runtimes.graph();
    let entries = app
        .graph_runtimes
        .focused_member()
        .and_then(|member| graph.get_node_by_id(member).map(|(key, _)| key))
        .map(|key| graph.node_history_projection(key).entries)
        .unwrap_or_default();
    if entries.len() < 2 {
        return Vec::new();
    }
    entries
        .into_iter()
        .map(|url| SectionRow {
            id: None,
            text: incipit::trail::short_url(&url),
            activate: Some(SectionActivate::Open(url)),
        })
        .collect()
}

fn gather_removed(app: &App) -> Vec<SectionRow> {
    let graph = app.graph_runtimes.graph();
    let mut seen = std::collections::HashSet::new();
    let nodes = app
        .removed
        .iter()
        .filter(|r| graph.get_node_key_by_id(r.node_id).is_none())
        .filter(|r| seen.insert(r.node_id))
        .map(|r| SectionRow {
            id: None,
            // The affordance IS the label: a Removed row must not read
            // identically to the same url's Recent row, or a text-addressed
            // click cannot tell recover from navigate.
            text: format!("Recover {}", incipit::trail::short_url(&r.url)),
            activate: Some(SectionActivate::Recover(r.node_id)),
        });
    // Closed sessions: the manifest trash holds each closed session's whole
    // directory, so the trash is the record (no parallel bin).
    let sessions = app.trash.iter().take(8).map(|m| {
        let label = m
            .display_name
            .clone()
            .unwrap_or_else(|| m.session_id.as_uuid().to_string()[..8].to_string());
        SectionRow {
            id: None,
            text: format!("Recover session {label}"),
            activate: Some(SectionActivate::RecoverSession(m.session_id)),
        }
    });
    nodes.chain(sessions).collect()
}

#[cfg(test)]
mod history_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{RemovedRecord, Update};

    #[test]
    fn diagnostic_rows_are_optional_read_only_and_preserve_explicit_unavailable_state() {
        let mut app = App::test_stub();
        assert_eq!(
            (DIAGNOSTICS_SECTION.gather)(&app)[0].text,
            "Diagnostics not sampled yet"
        );
        app.diagnostic_inspection = Some(Ok(apparatus_core::Inspection {
            lines: vec![apparatus_core::InspectionLine {
                id: "record/1".into(),
                text: "Operation: unavailable; cause: unavailable".into(),
            }],
        }));
        let rows = (DIAGNOSTICS_SECTION.gather)(&app);
        assert_eq!(rows[0].text, "Operation: unavailable; cause: unavailable");
        assert!(rows.iter().all(|row| row.activate.is_none()));
        assert_eq!(resolve(&["downloads".into()])[0].id, "downloads");
        assert_eq!(resolve(&["diagnostics".into()])[0].id, "diagnostics");
        app.diagnostic_inspection = Some(Err("invalid diagnostic inspection setting".into()));
        assert_eq!(
            (DIAGNOSTICS_SECTION.gather)(&app)[0].text,
            "Diagnostics unavailable: invalid diagnostic inspection setting"
        );
    }

    #[test]
    fn by_id_resolves_the_registered_providers() {
        assert_eq!(by_id("removed").map(|p| p.title), Some("Removed"));
        assert_eq!(by_id("recent").map(|p| p.title), Some("Recent"));
        assert_eq!(by_id("downloads").map(|p| p.title), Some("Downloads"));
        assert!(by_id("nope").is_none());
    }

    #[test]
    fn removed_section_gathers_absent_bin_records_only() {
        let mut app = App::test_stub();
        let id = uuid::Uuid::new_v4();
        // A record whose node is absent from the graph is a removed row.
        app.apply_update(Update::BinListed {
            records: vec![RemovedRecord {
                node_id: id,
                url: "https://gone.test/page".into(),
                title: None,
                tags: Vec::new(),
                deleted_at_ms: 1,
                nested: None,
                facets: None,
            }],
        });
        let rows = (REMOVED_SECTION.gather)(&app);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].text.contains("gone.test"));

        // Recovering re-mints the node under its ORIGINAL id -> present -> the
        // section derives it away. A plain open
        // would NOT, since it mints a new id and the tombstoned one stays.
        app.update(crate::action::Action::RecoverDeletedNode(id));
        assert!((REMOVED_SECTION.gather)(&app).is_empty());
    }
    #[test]
    fn completed_download_projects_from_durable_graph_facets() {
        let mut app = crate::app::App::test_stub();
        let key = app
            .graph_runtimes
            .visit("gemini://capsule.test/archive.bin");
        let node = app.graph_runtimes.graph().get_node(key).unwrap().id;
        crate::content_classes::set_download_record(
            &mut app.graph_runtimes,
            node,
            crate::content_classes::DownloadFacetRecord {
                source_url: "gemini://capsule.test/archive.bin",
                received_at_ms: 42,
                byte_size: 12,
                status: "completed",
                media_type: Some("application/octet-stream"),
                content_disposition: None,
                destination_path: Some("C:\\Downloads\\archive.bin"),
                content_hash: Some(&"22".repeat(32)),
                error: None,
            },
        )
        .unwrap();

        let rows = (DOWNLOADS_SECTION.gather)(&app);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].activate, None, "custody rows remain read-only");
        assert!(rows[0].text.contains("C:\\Downloads\\archive.bin"));
        let mut pane = crate::swatch_pane::SwatchPane::new(crate::swatch_pane::GLOSS_MINIMAP);
        pane.set_sections(vec![DOWNLOADS_SECTION]);
        pane.sync(&app, 640.0, 480.0);
        let _ = pane.scene(640, 480, 1.0);
        assert!(
            pane.resolve(
                &taproot::Selector::class("section-row")
                    .containing("archive.bin - completed - 12 bytes"),
                [0.0, 0.0, 640.0, 480.0]
            )
            .is_some()
        );
    }
    #[test]
    fn download_status_and_error_rows_keep_custody_order_and_inert_activation() {
        let mut app = App::test_stub();
        for (name, timestamp, status, error) in [
            ("older.bin", 1, "failed", Some("permission denied")),
            ("pending.bin", 2, "storing", None),
        ] {
            let url = format!("gemini://capsule.test/{name}");
            let key = app.graph_runtimes.visit(&url);
            let node = app.graph_runtimes.graph().get_node(key).unwrap().id;
            crate::content_classes::set_download_record(
                &mut app.graph_runtimes,
                node,
                crate::content_classes::DownloadFacetRecord {
                    source_url: &url,
                    received_at_ms: timestamp,
                    byte_size: 12,
                    status,
                    media_type: None,
                    content_disposition: None,
                    destination_path: None,
                    content_hash: None,
                    error,
                },
            )
            .unwrap();
        }
        let rows = (DOWNLOADS_SECTION.gather)(&app);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].text.contains("pending.bin - storing"));
        assert!(rows[1].text.contains("older.bin - failed"));
        assert!(rows[1].text.contains("permission denied"));
        assert!(rows.iter().all(|row| row.activate.is_none()));
    }
}
