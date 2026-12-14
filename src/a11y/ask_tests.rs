// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::action::Action;
use crate::ask::{AskAction, AskAnchor, AskKind};
use crate::ui::{GeminiTrustPrompt, SmolwebInputPrompt};

fn secret(node: uuid::Uuid) -> AskKind {
    AskKind::SmolwebInput(SmolwebInputPrompt {
        node,
        requested_url: "gemini://capsule.test/login".into(),
        input_url: "gemini://capsule.test/login".into(),
        prompt: "Password".into(),
        sensitive: true,
    })
}

fn trust(node: uuid::Uuid) -> AskKind {
    AskKind::GeminiTrust(GeminiTrustPrompt {
        node,
        requested_url: "gemini://capsule.test/".into(),
        fetch_url: "gemini://capsule.test/".into(),
        target: "capsule.test".into(),
        pinned: "aa".into(),
        seen: "bb".into(),
    })
}

#[test]
fn a_focused_ask_owns_host_focus_and_never_exposes_a_hidden_line() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("gemini://capsule.test/login");
    app.open_ask(AskAnchor::Tile(node), secret(node));
    app.update(Action::Ask(AskAction::Insert("hunter2".into())));

    let focus = host_input_focus(&app).expect("the focused Ask's line owns host focus");
    let tree = project_app(&app).to_tree_update(Some(focus));
    let line = &tree.nodes.iter().find(|(id, _)| *id == focus).unwrap().1;
    assert_eq!(line.role(), Role::PasswordInput);
    assert!(line.supports_action(accesskit::Action::Focus));
    let lines = a11y_lines(&app);
    assert!(lines.iter().any(|line| line.contains("Password")));
    assert!(!lines.iter().any(|line| line.contains("hunter2")));

    let focus_before = app.focus.clone();
    assert!(focus_host_input(&mut app, focus));
    assert_eq!(app.focus, focus_before);
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(node)));
}

#[test]
fn an_ask_behind_the_address_line_stays_in_the_tree_without_focus() {
    let mut app = App::test_stub();
    let (left, right) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    app.open_ask(AskAnchor::Tile(left), trust(left));
    app.open_ask(AskAnchor::Tile(right), trust(right));
    app.update(Action::OmnibarOpen { command: false });

    assert_eq!(
        host_input_focus(&app),
        Some(node_id_for_path("turnstone/chrome/omnibar"))
    );
    let lines = a11y_lines(&app);
    assert!(
        lines
            .iter()
            .filter(|line| line.contains("Certificate changed for capsule.test"))
            .count()
            >= 2,
        "each tile's Ask is in the tree: {lines:#?}"
    );
}

#[test]
fn a_permission_ask_is_a_dialog_with_every_choice_as_a_button() {
    let mut app = App::test_stub();
    app.apply_update(crate::action::Update::PermissionRequested {
        node: uuid::Uuid::new_v4(),
        id: inker::UserAgentRequestId::new(41),
        origin: "https://maps.example/path".into(),
        descriptors: vec![inker::PermissionDescriptor::Geolocation],
    });
    let lines = a11y_lines(&app);
    for label in ["Allow once", "Always allow", "Deny"] {
        assert!(lines.iter().any(|line| line == &format!("button: {label}")), "{label}");
    }
    assert!(
        lines
            .iter()
            .any(|line| line == "dialog: https://maps.example wants location")
    );
}

#[test]
fn a_sign_in_ask_exposes_its_fields_and_withholds_the_credentials() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("https://secure.example/");
    app.apply_update(crate::action::Update::AuthenticationRequested {
        node,
        id: inker::UserAgentRequestId::new(42),
        host: "secure.example".into(),
        port: 443,
        realm: Some("private".into()),
        scheme: "basic".into(),
        is_proxy: Some(false),
    });
    app.update(Action::InsertAuthentication("private-user".into()));
    app.update(Action::FocusAuthenticationField(
        crate::user_agent_decision::AuthenticationField::Password,
    ));
    app.update(Action::InsertAuthentication("private-password".into()));

    let text = a11y_lines(&app).join("\n");
    assert!(text.contains("textinput: Username"));
    assert!(text.contains("passwordinput: Password"));
    assert!(text.contains("button: Sign in") && text.contains("button: Cancel"));
    assert!(!text.contains("private-user") && !text.contains("private-password"));
    // The field the keys are in owns host input focus.
    let focus = host_input_focus(&app).expect("the password field has the keys");
    assert_eq!(
        focus,
        node_id_for_path(&format!(
            "turnstone/ask/tile/{}/field/password",
            app.asks.focused_anchor().and_then(|a| a.member()).unwrap()
        ))
    );
}
