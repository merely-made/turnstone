// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn rename_form_checks_exact_fields_and_utf8_byte_bound() {
    assert_eq!(
        rename_title(&[("title".into(), "é".into())], 2).unwrap(),
        "é"
    );
    assert!(rename_title(&[("title".into(), "é".into())], 1).is_err());
    assert!(rename_title(&[("other".into(), "x".into())], 5).is_err());
    assert!(
        rename_title(
            &[("title".into(), "x".into()), ("title".into(), "y".into())],
            5
        )
        .is_err()
    );
    assert!(rename_title(&[], 5).is_err());
}

#[test]
fn invalid_and_stale_forms_queue_nothing_but_a_valid_form_queues_one_edit() {
    let id = uuid::Uuid::new_v4();
    let data = graphshell_host::coop::Data {
        graph: pandect::SessionId(uuid::Uuid::new_v4()),
        owner: "owner".into(),
        guest: Some("guest".into()),
        access: "editor".into(),
        epoch: scenotime::SceneEpoch(3),
        revision: scenotime::Revision(4),
        nodes: vec![graphshell_host::coop::Node {
            id,
            address: "https://example.test/".into(),
            title: "Old".into(),
        }],
        authors: Vec::new(),
        relations: Vec::new(),
        record_actions: vec![graphshell_host::coop::RecordAction {
            record: id,
            action: "rename".into(),
            max_bytes: 4,
        }],
    };
    let (panel, receiver) = worker::Panel::test_guest(data);
    let mut state = State {
        panel: Some(panel),
        model: MereViewModel::default(),
        view: MereViewState::default(),
        focused: Some(id.to_string()),
        cards: HashMap::new(),
        layouts: Vec::new(),
        size: (1, 1),
        action_generation: uuid::Uuid::new_v4(),
    };
    let target = state.action_offers().unwrap().target;
    let request = |target: &str, title: &str| cambium::SurfaceActionSubmission {
        target: target.into(),
        action: "rename".into(),
        values: vec![("title".into(), title.into())],
    };
    assert!(
        state
            .submit_record_action(request(&target, "longer"))
            .is_err()
    );
    assert!(receiver.try_recv().is_err());
    assert!(state.submit_record_action(request("stale", "New")).is_err());
    assert!(receiver.try_recv().is_err());
    let offers = std::mem::take(
        &mut state
            .panel
            .as_mut()
            .unwrap()
            .update
            .data
            .as_mut()
            .unwrap()
            .record_actions,
    );
    assert!(state.submit_record_action(request(&target, "New")).is_err());
    assert!(receiver.try_recv().is_err());
    state
        .panel
        .as_mut()
        .unwrap()
        .update
        .data
        .as_mut()
        .unwrap()
        .record_actions = offers;
    state.submit_record_action(request(&target, "New")).unwrap();
    let (_, command) = receiver.try_recv().unwrap();
    assert!(matches!(command, worker::Command::Edit(_)));
    assert!(receiver.try_recv().is_err());
}
