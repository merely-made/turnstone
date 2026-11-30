// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn graph_navigation_read_adds_a_tab_and_keeps_existing_arrangements() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/first".into()));
    let first = app.graph_runtimes.focused_member().unwrap();
    app.update(Action::ReadGraphMember(first));
    let reader = app.active_pane.unwrap();
    let map = app.default_graph_pane();
    let second = app
        .with_graph_pane(map, |canvas| {
            canvas.open_member_as_new_node(Some(first), "https://example.test/second")
        })
        .unwrap();
    let graph_before = serde_json::to_value(app.graph_runtimes.graph().to_snapshot()).unwrap();
    app.pane_context = Default::default();
    app.update(Action::ReadGraphMember(second));
    let wb = app.workbench_for_pane(reader).unwrap();
    assert_eq!(wb.tile_count(), 2);
    assert_eq!(
        wb.slot_count(),
        1,
        "following a member uses the reading stack"
    );
    assert_eq!(app.browser_command_target().unwrap().0, second);
    app.update(Action::WorkbenchSplitOut {
        dragged: second,
        axis: crate::action::WbAxis::Row,
        after: true,
    });
    assert_eq!(app.workbench_for_pane(reader).unwrap().slot_count(), 2);
    app.update(Action::ReadGraphMember(first));
    assert_eq!(app.workbench_for_pane(reader).unwrap().slot_count(), 2);
    app.update(Action::RevealGraphMember(second));
    assert_eq!(app.active_pane, Some(map));
    assert_eq!(app.graph_pane_focused_member(map), Some(second));
    assert_eq!(app.workbench_for_pane(reader).unwrap().slot_count(), 2);
    assert_eq!(
        serde_json::to_value(app.graph_runtimes.graph().to_snapshot()).unwrap(),
        graph_before,
        "reading and revealing project existing graph data"
    );
}

#[test]
fn graph_navigation_fit_after_read_uses_the_new_pane_aperture() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://example.test/first".into()));
    let first = app.graph_runtimes.focused_member().unwrap();
    let pane = app.default_graph_pane();
    app.with_graph_pane(pane, |canvas| {
        canvas.open_member_as_new_node(Some(first), "https://example.test/second");
        canvas.set_physics_paused(true);
        canvas.set_layout_strategy(None);
    });
    app.graph_pane_frame(pane, 1024, 521).unwrap();
    app.update(Action::SetWorkspaceMap(false));
    app.update(Action::SetWorkspaceMap(true));
    app.update(Action::FitView);
    app.graph_pane_frame(pane, 638, 521).unwrap();
    app.with_graph_pane(pane, |canvas| {
        assert_eq!(canvas.viewport().view, (638, 521));
        let actual = canvas.viewport();
        canvas.fit_visible();
        let expected = canvas.viewport();
        assert_eq!(actual.offset, expected.offset);
        assert_eq!(actual.zoom, expected.zoom);
    });
    assert!(
        !app.graph_views.take_fit(pane),
        "one explicit fit is consumed by one frame"
    );
}

#[test]
fn boot_fits_the_sample_and_a_distant_saved_graph_to_the_first_sized_pane() {
    // Boot reads the family identity and the profile. Isolate both from other tests.
    const CHILD: &str = "TURNSTONE_STARTUP_FIT_TEST";
    if std::env::var_os(CHILD).is_none() {
        let dir = tempfile::tempdir().unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                std::thread::current().name().unwrap(),
                "--nocapture",
            ])
            .env("TURNSTONE_ROOT", dir.path().join("turnstone"))
            .env("MERE_ROOT", dir.path().join("family"))
            .env("TURNSTONE_OFFLINE", "1")
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    for reopen in [false, true] {
        let (mut app, _) = App::boot(None);
        let pane = app.default_graph_pane();
        app.graph_pane_frame(pane, 1, 1).unwrap();
        app.graph_pane_frame(pane, 420, 540).unwrap();
        app.with_graph_pane(pane, |canvas| {
            assert!(canvas.graph().node_count() > 1);
            for (key, _) in canvas.graph().nodes() {
                let (x, y) = canvas.screen_position_of(key).unwrap();
                assert!(
                    (0.0..420.0).contains(&x) && (0.0..540.0).contains(&y),
                    "reopened={reopen}, node at ({x}, {y})"
                );
                if reopen {
                    assert!(canvas.world_position_of(key).unwrap().x >= 8000.0);
                }
            }
        })
        .unwrap();
        if !reopen {
            app.with_graph_pane(pane, |canvas| {
                canvas.set_layout_strategy(None);
                canvas.set_physics_paused(true);
                let far: Vec<_> = canvas
                    .graph()
                    .nodes()
                    .enumerate()
                    .map(|(i, (_, node))| {
                        let x = 8000.0 + (i % 4) as f32 * 460.0;
                        let y = -4000.0 + (i / 4) as f32 * 360.0;
                        (node.id, (x, y))
                    })
                    .collect();
                canvas.seed_cartography(far);
            })
            .unwrap();
            app.refresh_facets();
            let dir = app.session_dir();
            crate::session_graph_file::save_profiled(
                &dir.join(pandect::session_graph_store::GRAPH_FILE),
                app.graph_runtimes.graph(),
                Some(pandect::graph_placement::PlacementProfile::RecordedStrataV1),
            )
            .unwrap();
            crate::session::save_node_facets(&dir, app.graph_runtimes.facets());
        }
    }
}
