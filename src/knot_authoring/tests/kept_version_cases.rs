// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::content_classes::{BuiltinContentClasses, NOTE_DOCUMENT_FACET};
use crate::document_versions::recovery_tests::connected_bridge;
use kernel::graph::{Graph, apply::add_node};
use uuid::Uuid;

#[test]
fn native_tiles_reopen_a_draft_with_its_profile_and_compare_without_writing() {
    for (ext, mime) in [("md", "text/markdown"), ("djot", "text/djot")] {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("notes");
        fs::create_dir(&folder).unwrap();
        let path = folder.join(format!("field.{ext}"));
        fs::write(&path, "# Original").unwrap();
        let address = file_address(&path);
        let (hub, _) = KnotHub::host(
            HostedKnot::Directory { root: folder },
            None,
            None,
            65536,
            Arc::new(|| {}),
        )
        .unwrap();
        let bridge = Arc::new(connected_bridge(dir.path()));
        let id = Uuid::new_v4();
        let session = Uuid::new_v4();
        let mut graph = Graph::new();
        add_node(&mut graph, Some(id), address.clone(), Default::default());
        let profile = periplus::FacetId::new(NOTE_DOCUMENT_FACET);
        crate::graph_facets::edit_graph_facets(&mut graph, |facets| {
            facets.set(
                id,
                profile.clone(),
                serde_json::json!({"version":1, "format":mime}),
                &BuiltinContentClasses::new().validator,
            )
        })
        .unwrap()
        .unwrap();
        bridge.project(session, &graph);
        *hub.checkpoint_hooks.lock().unwrap() = Some(bridge.clone());
        let opened = hub.open(&address).unwrap();
        let mut tile = KnotDocumentSession::new(hub, opened, (900, 600), false, false, false);
        focus_editor(&mut tile);
        assert!(tile.text_input(" draft"));
        let draft = tile.runner.state().editor.source().as_bytes().to_vec();
        assert_ne!(draft, b"# Original");
        let _ = tile.frame(900, 600);
        let (x, y) = tile
            .selector_point(&taproot::Selector::class("knot-keep-version"))
            .unwrap()
            .unwrap();
        assert!(matches!(tile.click_at(x, y), SessionClick::Handled));
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            tile.poll_checkpoint_clock();
            let status = tile.runner.state().checkpoint_status.as_deref();
            if status == Some("Version kept") {
                break;
            }
            assert!(
                status == Some("Keeping version") && Instant::now() < deadline,
                "{status:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        crate::graph_facets::edit_graph_facets(&mut graph, |facets| {
            facets.remove(&id, &profile);
        })
        .unwrap();
        bridge.project(session, &graph);
        focus_editor(&mut tile);
        assert!(tile.text_input(" later"));
        let live = tile.runner.state().editor.source().to_owned();
        tile.list_checkpoints();
        let entries = tile.runner.state().kept_versions.as_ref().unwrap();
        assert_eq!(entries.len(), 1);
        let (ticket, label) = entries[0].clone();
        tile.open_checkpoint(&ticket, label);
        let (_, _, bytes, context) = tile.runner.state().opened_version.as_ref().unwrap();
        assert_eq!(bytes, &draft);
        assert!(
            context.contains("note.document") && context.contains(mime),
            "{context}"
        );
        tile.compare_checkpoint(&ticket);
        let diff = tile.runner.state().kept_comparison.as_deref().unwrap();
        assert!(
            diff.contains("Draft: changed") && diff.contains("Document facets: changed"),
            "{diff}"
        );
        save_shortcut(&mut tile);
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Original");
        assert_eq!(tile.runner.state().editor.source(), live);
        bridge.lock();
        tile.poll_checkpoint_clock();
        assert!(tile.runner.state().opened_version.is_none());
        assert!(tile.runner.state().kept_comparison.is_none());
    }
}
