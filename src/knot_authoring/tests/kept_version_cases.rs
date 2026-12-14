// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::content_classes::{BuiltinContentClasses, NOTE_DOCUMENT_FACET};
use crate::document_versions::recovery_tests::connected_bridge;
use kernel::graph::{Graph, apply::add_node};
use uuid::Uuid;

// Optional readback of the actual tile scene. Normal CI does not require a GPU.
fn capture_review(scene: &netrender::Scene, ext: &str) {
    let Some(dir) = std::env::var_os("TURNSTONE_REVIEW_CAPTURE_DIR") else {
        return;
    };
    use netrender::{ColorLoad, NetrenderOptions, boot, create_netrender_instance};
    let handles = boot().unwrap();
    let texture = handles.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Document review"),
        size: wgpu::Extent3d {
            width: 900,
            height: 600,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
    });
    let renderer = create_netrender_instance(
        handles,
        NetrenderOptions {
            tile_cache_size: Some(64),
            enable_vello: true,
            ..Default::default()
        },
    )
    .unwrap();
    let view = texture.create_view(&Default::default());
    renderer.render_vello_scaled(scene, &view, ColorLoad::Clear(wgpu::Color::WHITE), 1.0);
    let pixels = renderer.wgpu_device.read_rgba8_texture(&texture, 900, 600);
    let png = crate::session::encode_rgba_png(&pixels, 900, 600).unwrap();
    fs::write(Path::new(&dir).join(format!("review-{ext}.png")), png).unwrap();
}

#[test]
fn native_tiles_reopen_a_draft_with_its_profile_and_compare_without_writing() {
    for (ext, mime, locked) in [
        ("md", "text/markdown", true),
        ("djot", "text/djot", true),
        ("md", "text/markdown", false),
        ("djot", "text/djot", false),
    ] {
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
        if !locked && ext == "md" {
            // Render the controls without connecting the test to a user's resident.
            tile.runner.update(|state| state.petitions.toggle());
            capture_review(&tile.frame(900, 600), "proposals");
            let (x, y) = tile
                .selector_point(&taproot::Selector::class("knot-proposal-packet"))
                .unwrap()
                .unwrap();
            assert!(matches!(tile.click_at(x, y), SessionClick::Handled));
            assert!(tile.text_input("packet"));
            assert_eq!(tile.runner.state().petitions.packet.text(), "packet");
            assert_eq!(tile.runner.state().editor.source(), "# Original");
            tile.runner.update(|state| state.petitions.toggle());
            #[cfg(feature = "peers")]
            {
                tile.request_group_version(group_versions::Action::Toggle);
                capture_review(&tile.frame(900, 600), "place");
                tile.request_group_version(group_versions::Action::Toggle);
            }
        }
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
        let diff = tile
            .runner
            .state()
            .review
            .kept_comparison
            .as_deref()
            .unwrap();
        assert!(
            diff.contains("Draft: changed") && diff.contains("Document facets: changed"),
            "{diff}"
        );
        save_shortcut(&mut tile);
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Original");
        assert_eq!(tile.runner.state().editor.source(), live);
        capture_review(&tile.frame(900, 600), ext);
        let (x, y) = tile
            .selector_point(&taproot::Selector::class("knot-restore"))
            .unwrap()
            .unwrap();
        assert!(matches!(tile.click_at(x, y), SessionClick::Handled));
        assert_eq!(tile.runner.state().editor.source().as_bytes(), draft);
        assert!(tile.runner.state().editor.draft_facets_dirty());
        let restored = tile.runner.state().editor.draft_facets().unwrap();
        assert_eq!(tile.runner.state().editor.saved_source(), "# Original");
        assert!(tile.runner.state().opened_version.is_none());
        for shift in [false, true] {
            assert!(tile.dispatch_key(KeyEvent::with_mods(
                Key::Character("z".into()),
                Modifiers {
                    ctrl: true,
                    shift,
                    ..Modifiers::default()
                }
            )));
            let editor = &tile.runner.state().editor;
            if shift {
                assert_eq!(editor.source().as_bytes(), draft);
                assert_eq!(editor.draft_facets().as_ref(), Some(&restored));
            } else {
                assert_eq!(editor.source(), live);
                assert!(editor.draft_facets().is_none());
            }
            assert_eq!(fs::read_to_string(&path).unwrap(), "# Original");
        }
        tile.list_checkpoints();
        tile.open_checkpoint(&ticket, "Retained".to_owned());
        tile.compare_checkpoint(&ticket);
        assert!(
            tile.runner
                .state()
                .review
                .kept_comparison
                .as_ref()
                .unwrap()
                .contains("Document facets: same")
        );
        if locked {
            bridge.lock();
            tile.poll_checkpoint_clock();
        } else {
            tile.runner.update(|state| {
                state.opened_version = None;
                state.review = Default::default();
            });
        }
        assert!(tile.runner.state().opened_version.is_none());
        assert!(tile.runner.state().review.kept_comparison.is_none());
        focus_editor(&mut tile);
        save_shortcut(&mut tile);
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            tile.drain_events();
            if !matches!(tile.runner.state().status, AuthoringStatus::Saving) {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(
            tile.runner.state().status,
            AuthoringStatus::Current
        ));
        assert_eq!(fs::read(&path).unwrap(), draft);
        assert_eq!(tile.runner.state().editor.saved_source().as_bytes(), draft);
        assert_eq!(
            tile.runner.state().editor.draft_facets_dirty(),
            locked,
            "{:?}",
            tile.runner.state().checkpoint_status
        );
        if locked {
            assert!(
                tile.runner
                    .state()
                    .checkpoint_status
                    .as_deref()
                    .unwrap()
                    .starts_with("Saved, version not kept")
            );
        } else {
            assert!(!tile.runner.state().editor.is_dirty());
            assert_eq!(
                tile.runner.state().editor.saved_facets().as_ref(),
                Some(&restored)
            );
            let deadline = Instant::now() + Duration::from_secs(20);
            while tile.runner.state().checkpoint_status.as_deref() == Some("Saved, keeping version")
            {
                tile.poll_checkpoint_clock();
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            let reopened = tile.hub.open(&address).unwrap();
            let other = KnotDocumentSession::new(
                tile.hub.clone(),
                reopened,
                (900, 600),
                false,
                false,
                false,
            );
            assert_eq!(
                other.runner.state().editor.draft_facets().as_ref(),
                Some(&restored)
            );
            assert!(!other.runner.state().editor.is_dirty());
        }
        // Undo after an explicit Save changes neither the saved base nor disk.
        assert!(tile.dispatch_key(KeyEvent::with_mods(
            Key::Character("z".into()),
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            }
        )));
        assert_eq!(tile.runner.state().editor.source(), live);
        assert!(tile.runner.state().editor.draft_facets().is_none());
        assert!(tile.runner.state().editor.is_dirty());
        assert_eq!(tile.runner.state().editor.saved_source().as_bytes(), draft);
        assert_eq!(fs::read(&path).unwrap(), draft);
    }
}
