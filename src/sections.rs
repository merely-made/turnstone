use std::collections::HashSet;

use kernel::graph::{GraphInputKey, NodeFacetStore};

use crate::app::App;

struct PageInputs {
    keys: [GraphInputKey; 4],
    facets: NodeFacetStore,
    hosted: HashSet<uuid::Uuid>,
}

#[derive(Default)]
pub(crate) struct PageRead<T> {
    inputs: Option<PageInputs>,
    answer: T,
}

impl<T> PageRead<T> {
    pub(crate) fn get(&mut self, app: &App, read: impl FnOnce(&App) -> T) -> &T {
        let graph = app.graph_runtimes.graph();
        let facets = app.graph_runtimes.facets();
        let hosted = &app.content.hosted_downloads;
        let keys = [
            graph.structural_input_key(),
            graph.content_input_key(),
            graph.visit_input_key(),
            graph.description_input_key(),
        ];
        let same = self.inputs.as_ref().is_some_and(|held| {
            held.keys == keys
                && held.hosted == *hosted
                && held.facets.unshared_nodes(facets).is_empty()
        });
        if !same {
            self.answer = read(app);
        }
        self.inputs = Some(PageInputs {
            keys,
            facets: facets.clone(),
            hosted: hosted.clone(),
        });
        &self.answer
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionActivate {
    BrowseLinks(crate::swatch_pane::LinkPage),
    Open(String),
    Recover(uuid::Uuid),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionRow {
    pub id: Option<String>,
    pub text: String,
    pub activate: Option<SectionActivate>,
}

#[derive(Clone, Copy)]
pub struct SectionProvider {
    pub id: &'static str,
    pub title: &'static str,
    pub of_pages: bool,
    pub gather: fn(&App) -> Vec<SectionRow>,
}

pub const RECENT_SECTION: SectionProvider = SectionProvider {
    id: "recent",
    title: "Recent",
    of_pages: true,
    gather: gather_recent,
};

pub const REMOVED_SECTION: SectionProvider = SectionProvider {
    id: "removed",
    title: "Removed",
    of_pages: false,
    gather: gather_removed,
};

pub const NODES_SECTION: SectionProvider = SectionProvider {
    id: "nodes",
    title: "Nodes",
    of_pages: true,
    gather: gather_nodes,
};

pub const DOWNLOADS_SECTION: SectionProvider = SectionProvider {
    id: "downloads",
    title: "Downloads",
    of_pages: true,
    gather: gather_downloads,
};

pub const DIAGNOSTICS_SECTION: SectionProvider = SectionProvider {
    id: "diagnostics",
    title: "Diagnostics",
    of_pages: false,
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

pub const ALL: &[SectionProvider] = &[
    RECENT_SECTION,
    REMOVED_SECTION,
    NODES_SECTION,
    DOWNLOADS_SECTION,
    DIAGNOSTICS_SECTION,
];

pub fn by_id(id: &str) -> Option<&'static SectionProvider> {
    ALL.iter().find(|p| p.id == id)
}

pub fn resolve(ids: &[String]) -> Vec<SectionProvider> {
    ids.iter().filter_map(|id| by_id(id).copied()).collect()
}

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
    newest_node_rows(app.graph_runtimes.graph(), 8)
}

fn newest_node_rows(graph: &kernel::graph::Graph, limit: usize) -> Vec<SectionRow> {
    let visited = graph
        .nodes()
        .enumerate()
        .map(|(place, (key, _))| {
            let at = graph.node_last_visited(key);
            let at = at.unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            (std::cmp::Reverse(at), place, key)
        })
        .collect();
    crate::session::first_in_order(visited, limit)
        .into_iter()
        .filter_map(|(_, _, key)| {
            let url = graph.get_node(key)?.url().to_string();
            Some(SectionRow {
                id: None,
                text: graph.node_display_label(key),
                activate: Some(SectionActivate::Open(url)),
            })
        })
        .collect()
}

fn gather_removed(app: &App) -> Vec<SectionRow> {
    let graph = app.graph_runtimes.graph();
    let mut seen = std::collections::HashSet::new();
    app.removed
        .iter()
        .filter(|r| graph.get_node_key_by_id(r.node_id).is_none())
        .filter(|r| seen.insert(r.node_id))
        .map(|r| SectionRow {
            id: None,
            text: format!("Recover {}", incipit::trail::short_url(&r.url)),
            activate: Some(SectionActivate::Recover(r.node_id)),
        })
        .collect()
}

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
    fn the_newest_pages_keep_their_order_through_ties() {
        use kernel::graph::apply::{GraphDelta, apply_graph_delta};
        let mut graph = kernel::graph::Graph::new();
        for (page, visited) in [3, 0, 5, 5, 0, 9, 3, 1, 5, 0, 7, 3].into_iter().enumerate() {
            let node_id = uuid::Uuid::from_u128(100 - page as u128);
            apply_graph_delta(
                &mut graph,
                GraphDelta::AddNode {
                    id: Some(node_id),
                    url: format!("https://page.test/{page}"),
                    position: Default::default(),
                },
            );
            apply_graph_delta(
                &mut graph,
                GraphDelta::ReplayTouchNodeLastVisitedById {
                    node_id,
                    timestamp_ms: visited * 1_000,
                },
            );
        }
        let page = |url: &str| url.rsplit('/').next().unwrap().parse::<usize>().unwrap();
        let nodes = |limit| {
            let rows = newest_node_rows(&graph, limit).into_iter();
            rows.map(|row| match row.activate {
                Some(SectionActivate::Open(url)) => page(&url),
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
        };
        let recent = |limit| {
            let urls = crate::session::recent_visited_urls(&graph, limit);
            urls.iter().map(|url| page(url)).collect::<Vec<_>>()
        };

        assert_eq!(nodes(20), [5, 10, 2, 3, 8, 0, 6, 11, 7, 1, 4, 9]);
        assert_eq!(nodes(8), nodes(20)[..8]);
        assert!(nodes(0).is_empty());
        assert_eq!(recent(20), [5, 10, 8, 3, 2, 11, 6, 0, 7, 9, 4, 1]);
        assert_eq!(recent(4), recent(20)[..4]);
        assert!(recent(0).is_empty());
    }

    #[test]
    fn rows_about_pages_are_read_again_only_when_a_page_changed() {
        let mut app = App::test_stub();
        let page = app.graph_runtimes.visit("gemini://first.test/");
        let node = app.graph_runtimes.graph().get_node(page).unwrap().id;
        for section in [RECENT_SECTION, NODES_SECTION, DOWNLOADS_SECTION] {
            assert!(section.of_pages);
        }
        let mut held: PageRead<Vec<SectionRow>> = PageRead::default();
        let reads = std::cell::Cell::new(0);
        let read = |app: &App| {
            reads.set(reads.get() + 1);
            let sections = [RECENT_SECTION, NODES_SECTION, DOWNLOADS_SECTION];
            let rows = sections.map(|section| (section.gather)(app));
            rows.concat()
        };
        let edits: [fn(&mut App, uuid::Uuid); 5] = [
            |_, _| {},
            |app, _| {
                app.graph_runtimes.visit("gemini://second.test/");
            },
            |app, node| {
                app.graph_runtimes
                    .set_node_title_for(node, "First".into());
            },
            |app, node| {
                let record = crate::content_classes::DownloadFacetRecord {
                    source_url: "gemini://first.test/",
                    received_at_ms: 1,
                    byte_size: 12,
                    status: "storing",
                    media_type: None,
                    content_disposition: None,
                    destination_path: None,
                    content_hash: None,
                    error: None,
                };
                crate::content_classes::set_download_record(
                    &mut app.graph_runtimes,
                    node,
                    record,
                )
                .unwrap();
            },
            |app, node| {
                app.content.hosted_downloads.insert(node);
            },
        ];
        for (step, edit) in edits.into_iter().enumerate() {
            edit(&mut app, node);
            let rows = held.get(&app, read).clone();
            assert_eq!(reads.get(), step + 1, "edit {step}");
            assert_eq!(rows, read(&app), "edit {step}");
            reads.set(step + 1);
            held.get(&app, read);
            assert_eq!(reads.get(), step + 1, "edit {step} read twice");
        }
    }

    #[test]
    fn removed_section_gathers_absent_bin_records_only() {
        let mut app = App::test_stub();
        let id = uuid::Uuid::new_v4();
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
