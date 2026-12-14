// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A page's permission or sign-in request as an Ask on its own tile.

use uuid::Uuid;

use super::super::App;
use crate::action::{Action, Effect, Update};
use crate::ask::{AskAction, AskAnchor, DecisionControl};
use crate::user_agent_decision::{AuthenticationField, PermissionChoice, UserAgentRequestKey};
use crate::web_policy::PermissionRetention;

fn key(node: Uuid, id: u64) -> UserAgentRequestKey {
    UserAgentRequestKey::new(node, inker::UserAgentRequestId::new(id))
}

fn permission(app: &mut App, node: Uuid, id: u64) -> UserAgentRequestKey {
    app.apply_update(Update::PermissionRequested {
        node,
        id: inker::UserAgentRequestId::new(id),
        origin: "https://maps.example/path".into(),
        descriptors: vec![inker::PermissionDescriptor::Geolocation],
    });
    key(node, id)
}

fn sign_in(app: &mut App, node: Uuid, id: u64) -> UserAgentRequestKey {
    app.apply_update(Update::AuthenticationRequested {
        node,
        id: inker::UserAgentRequestId::new(id),
        host: "secure.example".into(),
        port: 443,
        realm: Some("private".into()),
        scheme: "basic".into(),
        is_proxy: Some(false),
    });
    key(node, id)
}

fn focus(app: &mut App, node: Uuid) {
    app.update(Action::Ask(AskAction::Focus(AskAnchor::Tile(node))));
}

fn username(app: &App, node: Uuid) -> String {
    app.asks
        .active(AskAnchor::Tile(node))
        .and_then(|ask| ask.kind.decision())
        .map(|decision| decision.authentication.username.as_str().to_string())
        .unwrap()
}

fn dismissal(request: UserAgentRequestKey) -> Effect {
    Effect::AnswerPermissionRequest {
        request,
        answer: inker::PermissionAnswer::Dismiss,
        retention: PermissionRetention::OneShot,
    }
}

fn finished(app: &mut App, request: UserAgentRequestKey, answer: inker::PermissionAnswer) {
    app.apply_update(Update::PermissionRequestFinished {
        request,
        answer,
        retention: PermissionRetention::OneShot,
        terminal: true,
        result: Ok(()),
    });
}

#[test]
fn two_tiles_each_hold_a_permission_ask_and_answering_one_leaves_the_other() {
    let mut app = App::test_stub();
    let (left, right) = (Uuid::new_v4(), Uuid::new_v4());
    let first = permission(&mut app, left, 1);
    let second = permission(&mut app, right, 2);
    assert_eq!(app.asks.len(), 2);
    assert_eq!(app.asks.queued(AskAnchor::Tile(left)), 1);
    assert_eq!(app.asks.queued(AskAnchor::Tile(right)), 1);

    let effects = app.update(Action::ChoosePermission {
        request: first,
        choice: PermissionChoice::AllowOnce,
    });
    assert!(effects.contains(&Effect::AnswerPermissionRequest {
        request: first,
        answer: inker::PermissionAnswer::Grant,
        retention: PermissionRetention::OneShot,
    }));
    finished(&mut app, first, inker::PermissionAnswer::Grant);

    assert!(!app.asks.blocks_page_input(left));
    assert!(app.asks.blocks_page_input(right));
    assert_eq!(app.asks.request_id(second).is_some(), true);
    let effects = app.update(Action::ChoosePermission {
        request: second,
        choice: PermissionChoice::Deny,
    });
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::AnswerPermissionRequest {
            answer: inker::PermissionAnswer::Deny,
            ..
        }
    )));
}

#[test]
fn a_sign_in_ask_keeps_a_half_typed_username_when_focus_leaves_and_returns() {
    let mut app = App::test_stub();
    let (left, right) = app.open_side_by_side_tiles();
    sign_in(&mut app, left, 1);
    sign_in(&mut app, right, 2);
    assert_eq!(app.asks.focused_anchor(), Some(AskAnchor::Tile(left)));
    app.update(Action::InsertAuthentication("ali".into()));

    focus(&mut app, right);
    app.update(Action::InsertAuthentication("bob".into()));
    // Anything else taking the keys leaves every Ask pending, drafts intact.
    app.asks.blur();
    app.update(Action::InsertAuthentication("lost".into()));
    assert_eq!(username(&app, left), "ali");
    assert_eq!(username(&app, right), "bob");

    focus(&mut app, left);
    app.update(Action::InsertAuthentication("ce".into()));
    assert_eq!(username(&app, left), "alice");
    assert_eq!(username(&app, right), "bob");
}

#[test]
fn escape_denies_only_while_the_ask_has_focus() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("https://maps.example/path");
    let request = permission(&mut app, node, 1);

    // Opening the address line leaves it pending, and Escape there is the
    // address line's.
    app.update(Action::OmnibarOpen { command: false });
    assert_eq!(app.asks.focused_anchor(), None);
    assert!(app.update(Action::Ask(AskAction::Reject)).is_empty());
    app.update(Action::OmnibarClose);
    assert_eq!(app.asks.queued(AskAnchor::Tile(node)), 1);

    focus(&mut app, node);
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(effects.contains(&dismissal(request)));
    assert!(app.asks.is_empty());
}

#[test]
fn escape_on_a_sign_in_cancels_without_credentials() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("https://secure.example/");
    let request = sign_in(&mut app, node, 3);
    app.update(Action::InsertAuthentication("private-user".into()));
    let effects = app.update(Action::Ask(AskAction::Reject));
    assert!(effects.contains(&Effect::AnswerAuthenticationRequest {
        request,
        credentials: None,
        remember_for_process: false,
    }));
    assert!(app.asks.is_empty());
}

#[test]
fn closing_the_tile_dismisses_every_request_it_asked() {
    let mut app = App::test_stub();
    let (closing, kept) = (Uuid::new_v4(), Uuid::new_v4());
    let first = permission(&mut app, closing, 1);
    let second = permission(&mut app, closing, 2);
    permission(&mut app, kept, 3);

    let effects = app.reject_asks_on_tile(closing);
    assert!(effects.contains(&dismissal(first)));
    assert!(effects.contains(&dismissal(second)));
    assert_eq!(app.asks.queued(AskAnchor::Tile(closing)), 0);
    assert_eq!(app.asks.queued(AskAnchor::Tile(kept)), 1);
}

#[test]
fn a_second_request_from_a_tile_queues_and_shows_one_of_two() {
    let mut app = App::test_stub();
    let node = Uuid::new_v4();
    let first = permission(&mut app, node, 1);
    let second = permission(&mut app, node, 2);
    // The engine asking again for the same request returns the existing Ask.
    permission(&mut app, node, 1);
    let anchor = AskAnchor::Tile(node);
    assert_eq!(app.asks.queued(anchor), 2);
    assert_eq!(app.asks.band(anchor).unwrap().count.as_deref(), Some("1 of 2"));

    // The one behind cannot be answered before the one shown.
    assert!(
        app.update(Action::ChoosePermission {
            request: second,
            choice: PermissionChoice::Deny,
        })
        .is_empty()
    );
    app.update(Action::ChoosePermission {
        request: first,
        choice: PermissionChoice::Deny,
    });
    finished(&mut app, first, inker::PermissionAnswer::Deny);
    assert_eq!(app.asks.band(anchor).unwrap().request, Some(second));
    assert_eq!(app.asks.band(anchor).unwrap().count, None);
    assert!(
        !app.update(Action::ChoosePermission {
            request: second,
            choice: PermissionChoice::Deny,
        })
        .is_empty()
    );
}

#[test]
fn a_tile_with_a_request_holds_its_own_page_input_and_no_other() {
    let mut app = App::test_stub();
    let (asking, other) = (Uuid::new_v4(), Uuid::new_v4());
    permission(&mut app, asking, 1);
    assert!(app.asks.blocks_page_input(asking));
    assert!(!app.asks.blocks_page_input(other));
}

#[test]
fn a_request_for_a_node_with_no_open_tile_stays_pending() {
    let mut app = App::test_stub();
    let node = Uuid::new_v4();
    let request = permission(&mut app, node, 1);
    assert!(!app.member_tile_open(node));
    assert!(app.asks.request_id(request).is_some());
    assert!(app.asks.band(AskAnchor::Tile(node)).is_some());
}

#[test]
fn tab_and_enter_reach_every_control_without_the_pointer() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("https://maps.example/path");
    let request = permission(&mut app, node, 1);
    // A permission starts on no control, so a stray Enter grants nothing.
    assert!(app.update(Action::Ask(AskAction::Commit)).is_empty());

    app.update(Action::Ask(AskAction::Step(false)));
    app.update(Action::Ask(AskAction::Step(false)));
    let band = app.asks.band(AskAnchor::Tile(node)).unwrap();
    assert_eq!(
        band
            .buttons
            .iter()
            .filter(|b| b.selected)
            .map(|b| b.control)
            .collect::<Vec<_>>(),
        vec![DecisionControl::Choice(PermissionChoice::AlwaysAllow)]
    );
    let effects = app.update(Action::Ask(AskAction::Commit));
    assert!(effects.contains(&Effect::AnswerPermissionRequest {
        request,
        answer: inker::PermissionAnswer::Grant,
        retention: PermissionRetention::Remember,
    }));
}

#[test]
fn a_sign_in_is_filled_and_sent_from_the_keyboard() {
    let mut app = App::test_stub();
    let node = app.open_tile_in_front("https://secure.example/");
    let request = sign_in(&mut app, node, 5);
    app.update(Action::Ask(AskAction::Insert("ann".into())));
    app.update(Action::Ask(AskAction::Step(false)));
    app.update(Action::Ask(AskAction::Insert("pw".into())));
    app.update(Action::Ask(AskAction::Backspace));
    app.update(Action::Ask(AskAction::Insert("x".into())));
    // Remember is a control too: Tab to it, Space toggles it.
    app.update(Action::Ask(AskAction::Step(false)));
    app.update(Action::Ask(AskAction::Insert(" ".into())));
    let band = app.asks.band(AskAnchor::Tile(node)).unwrap();
    assert_eq!(band.fields[1].text, "\u{2022}\u{2022}");
    assert!(band.buttons[0].label.ends_with("on"));
    // Shift+Tab goes back to the password; Enter sends from any field.
    app.update(Action::Ask(AskAction::Step(true)));
    let effects = app.update(Action::Ask(AskAction::Commit));
    let Effect::AnswerAuthenticationRequest {
        credentials: Some((user, password)),
        remember_for_process,
        ..
    } = &effects[0]
    else {
        panic!("Enter did not send the sign-in: {effects:?}");
    };
    assert_eq!((user.as_str(), password.as_str()), ("ann", "px"));
    assert!(*remember_for_process);
    assert_eq!(effects[0], Effect::AnswerAuthenticationRequest {
        request,
        credentials: Some((user.clone(), password.clone())),
        remember_for_process: true,
    });
}

#[test]
fn a_refused_answer_ends_the_wait_and_shows_why() {
    let mut app = App::test_stub();
    let node = Uuid::new_v4();
    let request = permission(&mut app, node, 1);
    app.update(Action::ChoosePermission {
        request,
        choice: PermissionChoice::AllowOnce,
    });
    assert!(!app.asks.band(AskAnchor::Tile(node)).unwrap().buttons[0].enabled);
    app.apply_update(Update::PermissionRequestFinished {
        request,
        answer: inker::PermissionAnswer::Grant,
        retention: PermissionRetention::OneShot,
        terminal: false,
        result: Err("policy store".into()),
    });
    let band = app.asks.band(AskAnchor::Tile(node)).unwrap();
    assert!(band.buttons[0].enabled);
    assert_eq!(
        band.error.as_deref(),
        Some("Could not apply the permission decision")
    );
}

#[test]
fn a_sign_in_ask_never_prints_what_was_typed() {
    let mut app = App::test_stub();
    let node = Uuid::new_v4();
    sign_in(&mut app, node, 6);
    app.update(Action::InsertAuthentication("private-user".into()));
    app.update(Action::FocusAuthenticationField(AuthenticationField::Password));
    app.update(Action::InsertAuthentication("private-password".into()));
    let debug = format!("{:?}", app.asks);
    assert!(!debug.contains("private-user"));
    assert!(!debug.contains("private-password"));
}
