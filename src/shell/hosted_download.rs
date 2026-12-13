// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Native transfers are already written by the engine. Never fetch the URL
//! again or turn the referring page itself into a download.
use super::Shell;
use crate::{
    action::Effect,
    app::App,
    content_classes::{DownloadFacetRecord, set_download_record},
};
use inker::SurfaceDownloadEvent as Event;
use uuid::Uuid;

pub(super) struct Transfer {
    node: Uuid,
    url: String,
    started: u64,
    bytes: u64,
}

impl Transfer {
    fn begin(app: &mut App, source: Uuid, url: String, name: String) -> Option<Self> {
        let graph = app.graph_runtimes.graph_containing_member(source)?;
        let canvas = app.graph_runtimes.canvas_mut(graph)?;
        let selected = canvas.selected_members();
        let node = canvas.open_member_as_new_node(Some(source), &url);
        canvas.set_selected_members(&selected);
        if !name.is_empty() {
            canvas.set_node_title_for(node, name);
        }
        let started = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Some(Self {
            node,
            url,
            started,
            bytes: 0,
        })
    }

    fn project(
        &self,
        app: &mut App,
        status: &str,
        path: Option<&std::path::Path>,
        error: Option<&str>,
    ) -> Vec<Effect> {
        if status == "downloading" {
            app.content.hosted_downloads.insert(self.node);
        } else {
            app.content.hosted_downloads.remove(&self.node);
        }
        let Some(graph) = app.graph_runtimes.graph_containing_member(self.node) else {
            return vec![];
        };
        let Some(canvas) = app.graph_runtimes.canvas_mut(graph) else {
            return vec![];
        };
        let path = path.map(|p| p.to_string_lossy());
        if let Err(error) = set_download_record(
            canvas,
            self.node,
            DownloadFacetRecord {
                source_url: &self.url,
                received_at_ms: self.started,
                byte_size: self.bytes,
                status,
                media_type: None,
                content_disposition: None,
                destination_path: path.as_deref(),
                content_hash: None,
                error,
            },
        ) {
            app.note(crate::observe::AppEvent::DownloadFailed {
                node: self.node,
                error: error.to_string(),
            });
        }
        let mut effects = vec![Effect::Redraw];
        if status != "downloading" {
            effects.extend(app.graph_snapshot_save_effect(graph));
        }
        effects
    }
}

impl Shell {
    pub(super) fn hosted_download(&mut self, source: Uuid, event: Event) {
        let transfers = &mut self
            .content_sessions
            .hosted
            .entry(source)
            .or_default()
            .downloads;
        let effects = match event {
            Event::Started {
                id,
                url,
                suggested_filename,
                ..
            } => {
                if transfers.contains_key(&id) {
                    return;
                }
                let Some(transfer) =
                    Transfer::begin(&mut self.app, source, url, suggested_filename)
                else {
                    return;
                };
                let effects = transfer.project(&mut self.app, "downloading", None, None);
                transfers.insert(id, transfer);
                effects
            },
            Event::Progress {
                id, bytes_received, ..
            } => {
                let Some(transfer) = transfers.get_mut(&id) else {
                    return;
                };
                transfer.bytes = bytes_received;
                transfer.project(&mut self.app, "downloading", None, None)
            },
            Event::Finished {
                id,
                destination_path,
                error,
            } => {
                let Some(mut transfer) = transfers.remove(&id) else {
                    return;
                };
                if let Some(error) = error {
                    transfer.project(&mut self.app, "failed", None, Some(&error))
                } else {
                    if let Ok(metadata) = destination_path.metadata() {
                        transfer.bytes = metadata.len();
                    }
                    transfer.project(&mut self.app, "completed", Some(&destination_path), None)
                }
            },
            Event::Cancelled { id } => {
                let Some(transfer) = transfers.remove(&id) else {
                    return;
                };
                transfer.project(&mut self.app, "cancelled", None, None)
            },
        };
        self.run_effects(effects);
    }

    pub(super) fn interrupt_hosted_downloads(&mut self, node: Uuid) {
        let Some(state) = self.content_sessions.hosted.get_mut(&node) else {
            return;
        };
        let mut effects = vec![];
        for (_, transfer) in state.downloads.drain() {
            effects.extend(transfer.project(
                &mut self.app,
                "interrupted",
                None,
                Some("Page closed before the engine reported the result"),
            ));
        }
        if !effects.is_empty() {
            self.run_effects(effects);
        }
    }
}

#[test]
fn download_has_its_own_node_and_reports_progress_without_navigating_the_source() {
    let mut app = App::test_stub();
    app.update(crate::action::Action::OpenAddress(
        "https://example.test/".into(),
    ));
    let original = app.browser_command_target().unwrap();
    let mut transfer =
        Transfer::begin(&mut app, original.0, original.1.clone(), "score.pdf".into()).unwrap();
    assert_ne!(transfer.node, original.0);
    transfer.bytes = 123;
    transfer.project(&mut app, "downloading", None, None);
    assert_eq!(crate::sections::active_downloads(&app), 1);
    app.content.hosted_downloads.clear();
    assert_eq!(crate::sections::active_downloads(&app), 0);
    assert!(
        (crate::sections::DOWNLOADS_SECTION.gather)(&app)
            .iter()
            .any(|row| row.text.contains("interrupted"))
    );
    transfer.project(&mut app, "failed", None, Some("out of space"));
    assert_eq!(crate::sections::active_downloads(&app), 0);
    let rows = (crate::sections::DOWNLOADS_SECTION.gather)(&app);
    assert!(
        rows.iter()
            .any(|row| row.text.contains("123 bytes") && row.text.contains("out of space"))
    );
    assert_eq!(app.browser_command_target(), Some(original));
}

#[test]
fn in_flight_document_fetch_cannot_overwrite_a_hosted_page() {
    use crate::action::{Action, FetchedPage, Update};
    use crate::content::{ContentFacts, ContentLane};
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/file".into()));
    let (node, url) = app.browser_command_target().unwrap();
    for result in [
        Ok(FetchedPage {
            content_type: Some("application/octet-stream".into()),
            http_response: None,
            content_disposition: Some("attachment; filename=archive.bin".into()),
            bytes: vec![1],
            body: String::new(),
        }),
        Err("connection closed".into()),
    ] {
        let request = fetch::next_fetch_request_id();
        app.content.begin_fetch(node, request);
        app.content.note_live(
            node,
            Some(ContentFacts {
                engine: inker::routing::ENGINE_SCRYING_WEB.into(),
                lane: ContentLane::Surface,
                capabilities: Default::default(),
                structure: None,
                lineage: None,
            }),
        );
        let effects = app.apply_update(Update::PageFetched {
            request,
            node,
            url: url.clone(),
            result,
        });
        assert!(effects.is_empty(), "{effects:?}");
        assert!(app.node_uses_web_surface(node));
        assert_eq!(crate::sections::active_downloads(&app), 0);
    }
}

#[test]
fn native_transfer_preserves_multiple_selected_nodes() {
    let mut app = App::test_stub();
    app.update(crate::action::Action::OpenAddress(
        "https://example.test/".into(),
    ));
    let (source, url) = app.browser_command_target().unwrap();
    let graph = app.graph_runtimes.graph_containing_member(source).unwrap();
    let canvas = app.graph_runtimes.canvas_mut(graph).unwrap();
    let sibling = canvas.open_member_as_new_node(Some(source), "https://example.test/second");
    canvas.set_selected_members(&[source, sibling]);
    let transfer = Transfer::begin(&mut app, source, url, "archive.zip".into()).unwrap();
    let selected = app.graph_runtimes.canvas(graph).unwrap().selected_members();
    assert_eq!(selected.len(), 2);
    assert!(selected.contains(&source) && selected.contains(&sibling));
    assert!(!selected.contains(&transfer.node));
}
