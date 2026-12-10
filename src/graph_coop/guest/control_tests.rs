// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn state() -> (State, std::sync::mpsc::Receiver<(u64, worker::Command)>) {
    let data = graphshell_host::coop::Data {
        graph: pandect::SessionId(uuid::Uuid::new_v4()),
        owner: "owner".into(),
        guest: Some("guest".into()),
        access: "viewer".into(),
        epoch: scenotime::SceneEpoch(3),
        revision: scenotime::Revision(4),
        nodes: Vec::new(),
        authors: Vec::new(),
        relations: Vec::new(),
        record_actions: Vec::new(),
    };
    let (panel, receiver) = worker::Panel::test_guest(data);
    let state = State {
        panel: Some(panel),
        model: MereViewModel {
            status: ViewStatus::Ready,
            layout: "spectral.default".into(),
            ..Default::default()
        },
        view: MereViewState::default(),
        focused: None,
        cards: HashMap::new(),
        layouts: Vec::new(),
        size: (1, 1),
        action_generation: uuid::Uuid::new_v4(),
    };
    (state, receiver)
}

fn offered() -> Vec<(String, String)> {
    vec![
        ("spectral.default".into(), "Spectral".into()),
        ("grid.default".into(), "Grid".into()),
    ]
}

fn submission(state: &State, value: &str) -> cambium::SurfaceControlSubmission {
    cambium::SurfaceControlSubmission {
        revision: state.published_controls().unwrap().revision,
        id: crate::resident_graph::LAYOUT.into(),
        value: value.into(),
    }
}

#[test]
fn a_guest_offers_no_layout_while_the_reading_names_none() {
    let (state, _receiver) = state();
    assert_eq!(state.published_controls(), None);
}

#[test]
fn a_guest_layout_choice_changes_only_their_own_view_and_sends_nothing_to_the_host() {
    let (mut state, receiver) = state();
    state.layouts = offered();
    state.submit_control(submission(&state, "grid.default")).unwrap();
    assert_eq!(state.model.layout, "grid.default");
    assert!(receiver.try_recv().is_err(), "nothing reaches the owner");
}

#[test]
fn a_guest_submission_against_older_controls_is_refused() {
    let (mut state, receiver) = state();
    state.layouts = offered();
    let old = submission(&state, "grid.default");
    state.model.layout = "grid.default".into();
    assert_eq!(state.submit_control(old).unwrap_err(), cambium::STALE_CONTROLS);
    assert_eq!(state.model.layout, "grid.default");
    assert!(receiver.try_recv().is_err());
}
fn with_nodes(state: &mut State) {
    state.size = (800, 600);
    state.model.graph.nodes = ["a", "b", "c"]
        .map(|key| mere_view::NodeEntry {
            key: key.into(),
            label: key.into(),
            state: mere_view::NodeState::Available,
        })
        .into();
}

fn press(state: &State) -> cambium::SurfaceControlSubmission {
    cambium::SurfaceControlSubmission {
        revision: state.published_controls().unwrap().revision,
        id: crate::resident_graph::FIT.into(),
        value: String::new(),
    }
}

fn camera(state: &State) -> cambium::scope_navigation::ScopeCamera {
    state.view.camera_bookmark().expect("a mounted canvas")
}

#[test]
fn a_guest_publishes_fit_after_the_layout_choice_and_alone_when_none_is_offered() {
    let (mut state, _receiver) = state();
    with_nodes(&mut state);
    assert_eq!(
        state.published_controls().unwrap().controls.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["fit"]
    );
    let alone = state.published_controls().unwrap().revision;
    state.layouts = offered();
    let both = state.published_controls().unwrap();
    assert_ne!(both.revision, alone);
    assert_eq!(
        both.controls.iter().map(|c| (c.id.as_str(), c.group.as_str())).collect::<Vec<_>>(),
        [("layout", "layout"), ("fit", "layout")]
    );
}

#[test]
fn pressing_fit_refits_the_guests_camera_and_sends_nothing_to_the_host() {
    let (mut state, receiver) = state();
    with_nodes(&mut state);
    state.view.lay_out(&state.model, 800, 600);
    let _leaf = state.mere_view().paint_leaf(crate::resident_graph::node_color);
    let fitted = camera(&state);
    state.view.apply_and_lay_out(
        mere_view::MereViewEvent::CameraZoom((80., 65.), -140.),
        &state.model,
        800,
        600,
    );
    assert_ne!(camera(&state), fitted);
    state.submit_control(press(&state)).unwrap();
    assert_eq!(camera(&state), fitted);
    assert!(receiver.try_recv().is_err());
}

#[test]
fn a_stale_guest_fit_press_is_refused() {
    let (mut state, _receiver) = state();
    with_nodes(&mut state);
    state.layouts = offered();
    let old = press(&state);
    state.model.layout = "grid.default".into();
    assert_eq!(state.submit_control(old).unwrap_err(), cambium::STALE_CONTROLS);
}

#[test]
fn a_guest_reading_draws_neither_layouts_nor_fit_in_the_bar() {
    let (state, _receiver) = state();
    let data = state.panel.as_ref().unwrap().update.data.clone().unwrap();
    let (model, layouts, _cards) = surface_controls::reading(&data);
    assert!(model.hide_fit);
    assert!(model.layouts.is_empty());
    let _ = layouts;
}
