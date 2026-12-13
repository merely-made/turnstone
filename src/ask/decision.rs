// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A web permission or sign-in request as an Ask: the request, the draft
//! typed so far, and which control the keys are on. The draft lives on the
//! Ask, so two tiles can each hold a half-typed sign-in and moving focus away
//! and back loses nothing.

use crate::user_agent_decision::{
    AuthenticationDraft, AuthenticationField, PendingUserAgentDecision, PermissionChoice,
};

/// One control of a decision, in the order Tab visits them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionControl {
    Choice(PermissionChoice),
    Field(AuthenticationField),
    Remember,
    SignIn,
    Cancel,
}

const PERMISSION_CONTROLS: [DecisionControl; 3] = [
    DecisionControl::Choice(PermissionChoice::AllowOnce),
    DecisionControl::Choice(PermissionChoice::AlwaysAllow),
    DecisionControl::Choice(PermissionChoice::Deny),
];

const SIGN_IN_CONTROLS: [DecisionControl; 5] = [
    DecisionControl::Field(AuthenticationField::Username),
    DecisionControl::Field(AuthenticationField::Password),
    DecisionControl::Remember,
    DecisionControl::SignIn,
    DecisionControl::Cancel,
];

/// A web permission or sign-in request and the draft answer typed so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionAsk {
    pub decision: PendingUserAgentDecision,
    pub authentication: AuthenticationDraft,
    /// The answer has gone to the engine and its outcome is awaited.
    pub submitting: bool,
    /// Where the keys are among [`DecisionAsk::controls`]. A permission starts
    /// on none, so a stray Enter grants nothing; a sign-in starts on the
    /// username.
    pub stop: Option<usize>,
}

impl DecisionAsk {
    pub fn new(decision: PendingUserAgentDecision) -> Self {
        let stop = matches!(decision, PendingUserAgentDecision::Authentication { .. }).then_some(0);
        Self {
            decision,
            authentication: AuthenticationDraft::default(),
            submitting: false,
            stop,
        }
    }

    pub fn is_authentication(&self) -> bool {
        matches!(self.decision, PendingUserAgentDecision::Authentication { .. })
    }

    pub fn controls(&self) -> &'static [DecisionControl] {
        if self.is_authentication() {
            &SIGN_IN_CONTROLS
        } else {
            &PERMISSION_CONTROLS
        }
    }

    /// The control the keys are on, if any.
    pub fn selected(&self) -> Option<DecisionControl> {
        self.stop.and_then(|i| self.controls().get(i).copied())
    }

    /// Whether typed text goes into the draft: a sign-in not yet answered.
    pub fn accepts_text(&self) -> bool {
        self.is_authentication() && !self.submitting
    }

    /// Mark the answer as sent. False when one is already in flight.
    pub fn begin(&mut self) -> bool {
        !std::mem::replace(&mut self.submitting, true)
    }

    /// Tab (or Shift+Tab): move the keys to the next control, wrapping.
    pub fn step(&mut self, back: bool) -> bool {
        if self.submitting {
            return false;
        }
        let count = self.controls().len();
        let next = match (self.stop, back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(i), false) => (i + 1) % count,
            (Some(i), true) => (i + count - 1) % count,
        };
        self.stop = Some(next);
        if let DecisionControl::Field(field) = self.controls()[next] {
            self.authentication.field = field;
        }
        true
    }

    /// Put the keys in a sign-in field. True when something changed.
    pub fn focus_field(&mut self, field: AuthenticationField) -> bool {
        if !self.accepts_text() {
            return false;
        }
        let stop = self
            .controls()
            .iter()
            .position(|c| *c == DecisionControl::Field(field));
        let changed = self.authentication.field != field || self.stop != stop;
        self.authentication.field = field;
        self.stop = stop;
        changed
    }

    fn on_draft_field(&mut self) {
        let field = self.authentication.field;
        self.focus_field(field);
    }

    pub fn insert(&mut self, text: &str) -> bool {
        if !self.accepts_text() || text.is_empty() {
            return false;
        }
        self.on_draft_field();
        self.authentication.active_mut().push_str(text);
        true
    }

    pub fn backspace(&mut self) -> bool {
        if !self.accepts_text() {
            return false;
        }
        self.on_draft_field();
        self.authentication.active_mut().pop().is_some()
    }

    /// Whether a sign-in may be remembered until the app closes: only when
    /// the engine said whether a server or a proxy is asking.
    pub fn may_remember_credentials(&self) -> bool {
        matches!(
            self.decision,
            PendingUserAgentDecision::Authentication {
                is_proxy: Some(_),
                ..
            }
        )
    }

    pub fn toggle_remember(&mut self) -> bool {
        if !self.accepts_text() || !self.may_remember_credentials() {
            return false;
        }
        self.authentication.remember_for_process = !self.authentication.remember_for_process;
        true
    }
}
