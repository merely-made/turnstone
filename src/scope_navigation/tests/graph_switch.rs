// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::panes::{FrisketLayout, PaneNode, SessionId, SplitAxis};
use cartography::canvas::{CameraView, Canvas};

fn map(pane: PaneId, graph: GraphId) -> PaneNode {
    PaneNode::Leaf {
        pane_id: pane,
        content: PaneContent::Orrery,
        graph_id: graph,
    }
}

fn assert_fitted(app: &mut App, pane: PaneId, width: u32, height: u32) {
    app.graph_pane_frame(pane, width, height).unwrap();
    app.with_graph_pane(pane, |canvas| {
        assert_eq!(canvas.view_size(), (width, height));
        let bounds = canvas.layout_framing(0.0);
        assert!(bounds.nodes >= 2);
        assert_eq!(bounds.outside, 0);
        let camera = canvas.camera();
        assert!(canvas.fit_visible());
        assert_eq!(
            canvas.camera(),
            camera,
            "first draw must match the Fit command"
        );
    })
    .unwrap();
}

#[test]
fn session_switch_fits_split_and_detached_maps_and_keeps_the_pinned_graph_camera() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::test_stub_at(dir.path().into());
    let first = app.graph_runtimes.active_graph();
    let pinned = app.default_graph_pane();
    let manual = CameraView {
        offset: (-5000.0, 8300.0),
        zoom: 2.0,
    };
    app.sessions
        .insert(pandect::GraphSessionManifest::new(app.session_id, first));
    app.with_graph_pane(pinned, |canvas| {
        canvas.visit("mere://first/a");
        canvas.visit("mere://first/b");
        canvas.set_physics_paused(true);
        canvas.set_camera(manual);
    })
    .unwrap();
    let session = SessionId::new();
    let other = GraphId::new();
    app.sessions
        .insert(pandect::GraphSessionManifest::new(session, other));
    let path = crate::session::session_dir(dir.path(), session);
    std::fs::create_dir_all(&path).unwrap();
    crate::session_graph_file::save(
        &path.join(pandect::session_graph_store::GRAPH_FILE),
        Canvas::with_sample_graph().graph(),
    )
    .unwrap();
    let split = PaneId(30);
    let lens = PaneId(31);
    let primary = FrisketLayout {
        root: PaneNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: Box::new(map(pinned, first)),
            second: Box::new(map(split, other)),
        },
        ..Default::default()
    };
    crate::session::save_frisket_layout(&path, &primary);
    crate::session::save_lens_spaces(
        &path,
        &[Some(FrisketLayout {
            root: map(lens, other),
            ..Default::default()
        })],
    );

    assert!(
        app.update(Action::SwitchSession(session))
            .contains(&Effect::SwitchSession { id: session })
    );
    app.adopt_session(session);
    app.graph_runtimes.set_physics_paused(true);
    app.graph_pane_frame(lens, 1, 1).unwrap();
    assert_fitted(&mut app, split, 350, 590);
    assert_fitted(&mut app, lens, 780, 270);
    app.graph_pane_frame(pinned, 350, 590).unwrap();
    assert_eq!(app.with_graph_pane(pinned, |c| c.camera()), Some(manual));

    // Both graphs are now live. Visit the pinned graph and go Back to the
    // deliberately panned graph without re-adopting either session.
    app.with_graph_pane(split, |c| c.set_camera(manual))
        .unwrap();
    let place = ScopePlace {
        level: ScopeLevel::Graph,
        graph: first,
        root: None,
        focus: None,
        contexts: None,
    };
    let effects = app.update(Action::Scope(ScopeCommand::To(ScopeDestination::Place(
        place,
    ))));
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::SwitchSession { .. }))
    );
    assert_eq!(app.active_pane, Some(pinned));
    assert_fitted(&mut app, pinned, 350, 590);
    command(&mut app, ScopeDirection::Back);
    assert_eq!(app.active_pane, Some(split));
    assert_fitted(&mut app, split, 350, 590);
    app.with_graph_pane(split, |c| c.set_camera(manual))
        .unwrap();
    app.graph_pane_frame(split, 350, 590).unwrap();
    assert_eq!(app.with_graph_pane(split, |c| c.camera()), Some(manual));

    // The picker can be opened from a pinned graph in the same session.
    command(&mut app, ScopeDirection::Forward);
    assert_eq!(app.active_pane, Some(pinned));
    command(&mut app, ScopeDirection::Up);
    app.update(Action::SelectScopeMere(session));
    command(&mut app, ScopeDirection::Down);
    assert_eq!(app.active_pane, Some(split));
    assert_fitted(&mut app, split, 350, 590);
}
