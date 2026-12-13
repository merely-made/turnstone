// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::Action;
use crate::ask::{AskAction, AskAnchor, AskKind, DecisionAsk};
use crate::user_agent_decision::{PendingUserAgentDecision, PermissionChoice, UserAgentRequestKey};

fn request(member: Uuid, id: u64) -> UserAgentRequestKey {
    UserAgentRequestKey::new(member, inker::UserAgentRequestId::new(id))
}

fn permission(member: Uuid, id: u64) -> AskKind {
    AskKind::Decision(DecisionAsk::new(PendingUserAgentDecision::Permission {
        request: request(member, id),
        origin: "https://maps.example".into(),
        descriptors: vec![inker::PermissionDescriptor::Geolocation],
    }))
}

fn sign_in(member: Uuid, id: u64) -> AskKind {
    AskKind::Decision(DecisionAsk::new(PendingUserAgentDecision::Authentication {
        request: request(member, id),
        host: "secure.example".into(),
        port: 443,
        realm: Some("private".into()),
        scheme: "basic".into(),
        is_proxy: Some(false),
    }))
}

fn app_with_tile() -> (App, Uuid, crate::panes::PaneId) {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("mere://ask".into()));
    app.update(Action::OpenInWorkbench);
    let member = app.graph_runtimes.focused_member().unwrap();
    let owner = app
        .frisket
        .iter_leaves()
        .find(|(_, c, _)| matches!(c, crate::panes::PaneContent::Workbench))
        .unwrap()
        .0;
    (app, member, owner)
}

#[test]
fn a_permission_band_shows_its_origin_and_every_choice_and_a_click_answers() {
    let (mut app, member, owner) = app_with_tile();
    app.open_ask(AskAnchor::Tile(member), permission(member, 5));
    let mut pane = WorkbenchPane::new();
    pane.sync(&app, owner, 800.0, 600.0);
    pane.scene(800, 600, 1.0);

    let deny = {
        let dom = pane.dom.borrow();
        let html = dom.outer_html(dom.document());
        assert!(html.contains("maps.example wants location"));
        let buttons = dom.all_with_class(dom.document(), "ask-button");
        assert_eq!(buttons.len(), 3);
        for label in ["Allow once", "Always allow", "Deny"] {
            assert!(html.contains(label), "{label}");
        }
        pane.layout.visible_rect(&dom, buttons[2]).unwrap()
    };
    pane.click(deny.0 + deny.2 / 2.0, deny.1 + deny.3 / 2.0, 800, 600);
    let actions = pane.take_read_actions();
    assert!(actions.contains(&Action::ChoosePermission {
        request: request(member, 5),
        choice: PermissionChoice::Deny,
    }));
    assert!(actions.contains(&Action::Ask(AskAction::Focus(AskAnchor::Tile(member)))));
}

#[test]
fn a_sign_in_band_masks_the_password_and_the_band_grows_with_its_rows() {
    let (mut app, member, owner) = app_with_tile();
    let page_before = {
        let mut pane = WorkbenchPane::new();
        pane.sync(&app, owner, 800.0, 600.0);
        pane.tiling().cells[0].body()
    };
    app.open_ask(AskAnchor::Tile(member), sign_in(member, 6));
    app.update(Action::InsertAuthentication("private-user".into()));
    app.update(Action::Ask(AskAction::Step(false)));
    app.update(Action::Ask(AskAction::Insert("private-password".into())));

    let mut pane = WorkbenchPane::new();
    pane.sync(&app, owner, 800.0, 600.0);
    let cell = pane.tiling().cells[0].clone();
    // Prompt, two fields and the button row.
    assert_eq!(
        cell.ask_rect().h,
        4.0 * cambium::ShellMetrics::DOCUMENT_ROW_HEIGHT
    );
    assert_eq!(cell.body().h, page_before.h - cell.ask_rect().h);
    let dom = pane.dom.borrow();
    let html = dom.outer_html(dom.document());
    assert!(html.contains("private-user"));
    assert!(!html.contains("private-password"));
    assert!(html.contains(&"\u{2022}".repeat(16)));
    assert!(html.contains("Sign in") && html.contains("Cancel"));
    assert!(html.contains("Remember until close: off"));
    assert_eq!(dom.all_with_class(dom.document(), "ask-field-active").len(), 1);
}

#[test]
fn an_answer_in_flight_disables_the_choices() {
    let (mut app, member, owner) = app_with_tile();
    app.open_ask(AskAnchor::Tile(member), permission(member, 7));
    app.update(Action::ChoosePermission {
        request: request(member, 7),
        choice: PermissionChoice::AllowOnce,
    });
    let mut pane = WorkbenchPane::new();
    pane.sync(&app, owner, 800.0, 600.0);
    pane.scene(800, 600, 1.0);
    let rect = {
        let dom = pane.dom.borrow();
        assert_eq!(dom.all_with_class(dom.document(), "ask-disabled").len(), 3);
        let first = dom.all_with_class(dom.document(), "ask-button")[0];
        pane.layout.visible_rect(&dom, first).unwrap()
    };
    pane.click(rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0, 800, 600);
    assert!(
        !pane
            .take_read_actions()
            .iter()
            .any(|action| matches!(action, Action::ChoosePermission { .. }))
    );
}
