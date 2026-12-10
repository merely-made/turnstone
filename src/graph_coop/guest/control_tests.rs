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