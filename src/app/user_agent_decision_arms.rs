// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A page's permission or sign-in request, as an Ask on the tile that asked
//! (synthesis D35, D38). The Ask holds the request, the draft and the queue
//! place; this file is what each answer does with the engine.

use crate::action::Effect;
use crate::ask::{AskAnchor, AskId, AskKind, DecisionAsk, DecisionControl};
use crate::observe::AppEvent;
use crate::user_agent_decision::{
    AuthenticationField, PendingUserAgentDecision, PermissionChoice, UserAgentRequestKey,
};
use crate::web_policy::PermissionRetention;

use super::App;

impl App {
    /// The Ask for `request`, when it is the one its tile shows now and no
    /// answer for it is in flight. A request queued behind another cannot be
    /// answered yet, and a stale request names no Ask.
    fn answerable_decision(&self, request: UserAgentRequestKey, sign_in: bool) -> Option<AskId> {
        let id = self.asks.request_id(request)?;
        let ask = self.asks.active(AskAnchor::Tile(request.node))?;
        let decision = ask.kind.decision()?;
        (ask.id == id && decision.is_authentication() == sign_in && !decision.submitting)
            .then_some(id)
    }

    /// Mark the answer for `request` as sent, clearing the last refusal.
    fn begin_decision(&mut self, request: UserAgentRequestKey, sign_in: bool) -> bool {
        let Some(id) = self.answerable_decision(request, sign_in) else {
            return false;
        };
        let Some(ask) = self.asks.get_mut(id) else {
            return false;
        };
        ask.error = None;
        ask.kind.decision_mut().is_some_and(DecisionAsk::begin)
    }

    pub(super) fn choose_permission(
        &mut self,
        request: UserAgentRequestKey,
        choice: PermissionChoice,
    ) -> Vec<Effect> {
        if !self.begin_decision(request, false) {
            return Vec::new();
        }
        let (answer, retention) = match choice {
            PermissionChoice::AllowOnce => {
                (inker::PermissionAnswer::Grant, PermissionRetention::OneShot)
            },
            PermissionChoice::AlwaysAllow => (
                inker::PermissionAnswer::Grant,
                PermissionRetention::Remember,
            ),
            PermissionChoice::Deny => {
                (inker::PermissionAnswer::Deny, PermissionRetention::Remember)
            },
            PermissionChoice::Dismiss => (
                inker::PermissionAnswer::Dismiss,
                PermissionRetention::OneShot,
            ),
        };
        vec![
            Effect::AnswerPermissionRequest {
                request,
                answer,
                retention,
            },
            Effect::Redraw,
        ]
    }

    /// Edit the draft of the decision that holds the keys. Nothing happens
    /// when the focused Ask is not a decision or the edit changed nothing.
    pub(super) fn edit_focused_decision(
        &mut self,
        edit: impl FnOnce(&mut DecisionAsk) -> bool,
    ) -> Vec<Effect> {
        let Some(ask) = self.asks.focused_mut() else {
            return Vec::new();
        };
        let AskKind::Decision(decision) = &mut ask.kind else {
            return Vec::new();
        };
        if !edit(decision) {
            return Vec::new();
        }
        ask.error = None;
        vec![Effect::Redraw]
    }

    pub(super) fn focus_authentication_field(&mut self, field: AuthenticationField) -> Vec<Effect> {
        self.edit_focused_decision(|decision| decision.focus_field(field))
    }

    pub(super) fn insert_authentication(&mut self, text: String) -> Vec<Effect> {
        self.edit_focused_decision(|decision| decision.insert(&text))
    }

    pub(super) fn backspace_authentication(&mut self) -> Vec<Effect> {
        self.edit_focused_decision(DecisionAsk::backspace)
    }

    pub(super) fn toggle_authentication_memory(&mut self) -> Vec<Effect> {
        self.edit_focused_decision(DecisionAsk::toggle_remember)
    }

    /// Tab (or Shift+Tab) in the focused decision.
    pub(super) fn step_focused_decision(&mut self, back: bool) -> Vec<Effect> {
        self.edit_focused_decision(|decision| decision.step(back))
    }

    /// Enter (or Space on a button) in a decision: do what the control the
    /// keys are on does. A permission with the keys on none does nothing.
    pub(super) fn commit_decision(&mut self, id: AskId) -> Vec<Effect> {
        let Some(decision) = self.asks.get(id).and_then(|ask| ask.kind.decision()) else {
            return Vec::new();
        };
        let request = decision.decision.request();
        match decision.selected() {
            Some(DecisionControl::Choice(choice)) => self.choose_permission(request, choice),
            Some(DecisionControl::Field(_) | DecisionControl::SignIn) => {
                self.submit_authentication(request)
            },
            Some(DecisionControl::Remember) => self.toggle_authentication_memory(),
            Some(DecisionControl::Cancel) => self.cancel_authentication(request),
            None => Vec::new(),
        }
    }

    pub(super) fn submit_authentication(&mut self, request: UserAgentRequestKey) -> Vec<Effect> {
        if !self.begin_decision(request, true) {
            return Vec::new();
        }
        let Some((draft, may_remember)) = self
            .asks
            .request_id(request)
            .and_then(|id| self.asks.get(id))
            .and_then(|ask| ask.kind.decision())
            .map(|decision| {
                (
                    decision.authentication.clone(),
                    decision.may_remember_credentials(),
                )
            })
        else {
            return Vec::new();
        };
        vec![
            Effect::AnswerAuthenticationRequest {
                request,
                credentials: Some((draft.username, draft.password)),
                remember_for_process: may_remember && draft.remember_for_process,
            },
            Effect::Redraw,
        ]
    }

    pub(super) fn cancel_authentication(&mut self, request: UserAgentRequestKey) -> Vec<Effect> {
        if !self.begin_decision(request, true) {
            return Vec::new();
        }
        vec![
            Effect::AnswerAuthenticationRequest {
                request,
                credentials: None,
                remember_for_process: false,
            },
            Effect::Redraw,
        ]
    }

    /// Open the Ask for a request a page made, on the tile that asked. The
    /// tile need not be open: the Ask waits in the store until it is shown.
    fn open_decision(&mut self, decision: PendingUserAgentDecision) -> bool {
        let request = decision.request();
        if self.asks.request_id(request).is_some() {
            return false;
        }
        self.open_ask(
            AskAnchor::Tile(request.node),
            AskKind::Decision(DecisionAsk::new(decision)),
        );
        true
    }

    pub(super) fn apply_permission_requested(
        &mut self,
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        origin: String,
        descriptors: Vec<inker::PermissionDescriptor>,
    ) -> Vec<Effect> {
        let request = UserAgentRequestKey::new(node, id);
        let origin = crate::web_policy::canonical_origin(&origin);
        if !self.open_decision(PendingUserAgentDecision::Permission {
            request,
            origin: origin.clone(),
            descriptors: descriptors.clone(),
        }) {
            return Vec::new();
        }
        self.events.push(AppEvent::PermissionRequested {
            node,
            id,
            origin,
            descriptors,
        });
        vec![Effect::Redraw]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_authentication_requested(
        &mut self,
        node: uuid::Uuid,
        id: inker::UserAgentRequestId,
        host: String,
        port: u16,
        realm: Option<String>,
        scheme: String,
        is_proxy: Option<bool>,
    ) -> Vec<Effect> {
        let request = UserAgentRequestKey::new(node, id);
        let host = host.to_ascii_lowercase();
        let scheme = scheme.to_ascii_lowercase();
        if !self.open_decision(PendingUserAgentDecision::Authentication {
            request,
            host: host.clone(),
            port,
            realm: realm.clone(),
            scheme: scheme.clone(),
            is_proxy,
        }) {
            return Vec::new();
        }
        self.events.push(AppEvent::AuthenticationRequested {
            node,
            id,
            host,
            realm,
            scheme,
        });
        vec![Effect::Redraw]
    }

    /// The engine has taken (or refused) an answer. A terminal outcome closes
    /// the Ask; a refusal that leaves the request pending ends the wait and
    /// shows why. An Ask already rejected (Escape, tile close) has no state
    /// left to update; the outcome event still goes out.
    fn finish_decision(
        &mut self,
        request: UserAgentRequestKey,
        terminal: bool,
        error: Option<String>,
    ) {
        if terminal {
            self.asks.resolve_request(request);
            return;
        }
        let Some(id) = self.asks.request_id(request) else {
            return;
        };
        let shown = self.asks.active(AskAnchor::Tile(request.node)).map(|a| a.id) == Some(id);
        if let Some(ask) = self.asks.get_mut(id) {
            if let Some(decision) = ask.kind.decision_mut() {
                decision.submitting = false;
            }
            if shown {
                ask.error = error;
            }
        }
    }

    pub(super) fn apply_permission_request_finished(
        &mut self,
        request: UserAgentRequestKey,
        answer: inker::PermissionAnswer,
        retention: PermissionRetention,
        terminal: bool,
        result: Result<(), String>,
    ) -> Vec<Effect> {
        let succeeded = result.is_ok();
        let error = result
            .is_err()
            .then(|| "Could not apply the permission decision".to_string());
        self.finish_decision(request, terminal, error);
        self.events.push(AppEvent::PermissionAnswered {
            node: request.node,
            id: request.id,
            answer,
            remembered: retention == PermissionRetention::Remember,
            succeeded,
        });
        vec![Effect::Redraw]
    }

    pub(super) fn apply_authentication_request_finished(
        &mut self,
        request: UserAgentRequestKey,
        supplied_credentials: bool,
        remember_for_process: bool,
        terminal: bool,
        result: Result<(), String>,
    ) -> Vec<Effect> {
        let succeeded = result.is_ok();
        let error = result
            .is_err()
            .then(|| "Could not answer the authentication request".to_string());
        self.finish_decision(request, terminal, error);
        self.events.push(AppEvent::AuthenticationAnswered {
            node: request.node,
            id: request.id,
            supplied_credentials,
            remembered_for_process: remember_for_process,
            succeeded,
        });
        vec![Effect::Redraw]
    }

    pub(super) fn apply_user_agent_request_withdrawn(
        &mut self,
        request: UserAgentRequestKey,
        kind: &'static str,
        reason: &'static str,
    ) -> Vec<Effect> {
        if self.asks.resolve_request(request).is_none() {
            return Vec::new();
        }
        self.events.push(AppEvent::UserAgentRequestWithdrawn {
            node: request.node,
            id: request.id,
            kind,
            reason,
        });
        vec![Effect::Redraw]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, Update};

    fn permission_update(node: uuid::Uuid, id: u64, origin: &str) -> crate::action::Update {
        Update::PermissionRequested {
            node,
            id: inker::UserAgentRequestId::new(id),
            origin: origin.into(),
            descriptors: vec![inker::PermissionDescriptor::Geolocation],
        }
    }

    #[test]
    fn permission_choice_is_retained_and_lowers_the_captured_request() {
        let mut app = App::test_stub();
        let node = uuid::Uuid::new_v4();
        app.apply_update(permission_update(node, 7, "https://maps.example/path"));
        app.update(Action::ReseedLayout);

        let request = app
            .asks
            .iter()
            .find_map(|ask| ask.kind.request())
            .expect("retained request survived redraw-producing work");
        let effects = app.update(Action::ChoosePermission {
            request,
            choice: PermissionChoice::AlwaysAllow,
        });
        assert!(effects.contains(&Effect::AnswerPermissionRequest {
            request,
            answer: inker::PermissionAnswer::Grant,
            retention: PermissionRetention::Remember,
        }));
        let ask = app.asks.get(app.asks.request_id(request).unwrap()).unwrap();
        assert!(ask.kind.decision().unwrap().submitting);
    }

    #[test]
    fn withdrawn_request_cannot_answer_a_later_navigation() {
        let mut app = App::test_stub();
        let node = uuid::Uuid::new_v4();
        app.apply_update(permission_update(node, 9, "https://old.example/"));
        let stale = app.asks.iter().find_map(|ask| ask.kind.request()).unwrap();
        app.apply_update(Update::UserAgentRequestWithdrawn {
            request: stale,
            kind: "permission",
            reason: "navigation-started",
        });
        app.apply_update(permission_update(node, 10, "https://new.example/"));

        assert!(
            app.update(Action::ChoosePermission {
                request: stale,
                choice: PermissionChoice::AlwaysAllow,
            })
            .is_empty()
        );
        assert_eq!(
            app.asks.iter().find_map(|ask| ask.kind.request()),
            Some(UserAgentRequestKey::new(
                node,
                inker::UserAgentRequestId::new(10)
            ))
        );
    }

    #[test]
    fn ambiguous_authentication_shows_authority_and_refuses_process_memory() {
        let mut app = App::test_stub();
        let node = uuid::Uuid::new_v4();
        let id = inker::UserAgentRequestId::new(12);
        app.apply_update(Update::AuthenticationRequested {
            node,
            id,
            host: "secure.example".into(),
            port: 443,
            realm: None,
            scheme: "basic".into(),
            is_proxy: None,
        });
        let request = UserAgentRequestKey::new(node, id);
        let ask = app.asks.request_id(request).unwrap();
        let decision = |app: &App| app.asks.get(ask).unwrap().kind.decision().unwrap().clone();
        let prompt = decision(&app).decision.prompt();
        assert!(prompt.contains("server or proxy secure.example:443"));
        app.update(Action::ToggleAuthenticationMemory);
        assert!(!decision(&app).authentication.remember_for_process);
        let band = app.asks.band(AskAnchor::Tile(node)).unwrap();
        let remember = band
            .buttons
            .iter()
            .find(|button| button.control == DecisionControl::Remember)
            .unwrap();
        assert_eq!(remember.label, "Ask each time");
        assert!(!remember.enabled);
        app.asks
            .get_mut(ask)
            .and_then(|ask| ask.kind.decision_mut())
            .unwrap()
            .authentication
            .remember_for_process = true;
        let effects = app.update(Action::SubmitAuthentication { request });
        assert!(matches!(
            effects[0],
            Effect::AnswerAuthenticationRequest {
                remember_for_process: false,
                ..
            }
        ));
    }

    #[test]
    fn authentication_secrets_are_redacted_and_absent_from_observation() {
        let mut app = App::test_stub();
        let node = app.open_tile_in_front("https://secure.example/");
        let id = inker::UserAgentRequestId::new(11);
        app.apply_update(Update::AuthenticationRequested {
            node,
            id,
            host: "secure.example".into(),
            port: 443,
            realm: Some("private".into()),
            scheme: "basic".into(),
            is_proxy: Some(false),
        });
        app.update(Action::InsertAuthentication("private-user".into()));
        app.update(Action::FocusAuthenticationField(
            AuthenticationField::Password,
        ));
        app.update(Action::InsertAuthentication("private-password".into()));
        app.update(Action::ToggleAuthenticationMemory);
        let request = UserAgentRequestKey::new(node, id);
        let effects = app.update(Action::SubmitAuthentication { request });

        let Effect::AnswerAuthenticationRequest {
            request: lowered_request,
            credentials: Some((username, password)),
            remember_for_process,
        } = &effects[0]
        else {
            panic!("authentication did not lower to an exact credential answer");
        };
        assert_eq!(*lowered_request, request);
        assert_eq!(username.as_str(), "private-user");
        assert_eq!(password.as_str(), "private-password");
        assert!(*remember_for_process);
        let debug = format!("{effects:?}");
        assert!(!debug.contains("private-user"));
        assert!(!debug.contains("private-password"));
        assert!(debug.contains("[redacted]"));
        let observation = format!("{:?}", crate::observe::snapshot(&app));
        assert!(!observation.contains("private-user"));
        assert!(!observation.contains("private-password"));
    }
}

#[cfg(test)]
#[path = "ask_decision_tests.rs"]
mod ask_tests;
