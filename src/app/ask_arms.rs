// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The app's side of Asks (synthesis D35, D36, D38): opening one, the keys a
//! focused Ask takes, and what rejecting one undoes. The store
//! ([`crate::ask::AskStore`]) only says which Ask it was.

use uuid::Uuid;

use super::App;
use crate::action::Effect;
use crate::ask::{Ask, AskAction, AskAnchor, AskId, AskKind, AskRejection, DecisionControl};
use crate::observe::AppEvent;

impl App {
    /// Queue `kind` on `anchor`. It takes the keys only when no other Ask
    /// holds them and the address line is closed, so an Ask opening behind
    /// someone's typing never steals a keystroke.
    pub(crate) fn open_ask(&mut self, anchor: AskAnchor, kind: AskKind) -> AskId {
        let id = self.asks.open(anchor, kind);
        let drawn = self.ask_anchor_drawn(anchor);
        if drawn {
            let mut shown = self.asks.shown().clone();
            shown.insert(anchor);
            self.asks.set_shown(shown);
        }
        if drawn && self.asks.focused().is_none() && !self.omnibar.open {
            self.asks.focus(anchor);
        }
        id
    }

    /// Whether the band of an Ask on `anchor` is on screen now (D64): a
    /// window anchor always, a tile when its page is the front tab of a
    /// stack. The Ask that holds the keys is always one that is drawn.
    pub(crate) fn ask_anchor_drawn(&self, anchor: AskAnchor) -> bool {
        match anchor {
            AskAnchor::Window(_) => true,
            AskAnchor::Tile(member) => self.member_placed(member, true),
        }
    }

    /// Whether `member`'s tab is behind another with an Ask waiting on it:
    /// the tab strip marks it (D64).
    pub(crate) fn tab_waiting_ask(&self, member: Uuid) -> bool {
        let anchor = AskAnchor::Tile(member);
        self.asks.queued(anchor) > 0 && !self.ask_anchor_drawn(anchor)
    }

    /// Bring the keys in line with what is drawn (D64), after anything that
    /// may have moved a stack's front tab, closed a tile or adopted a layout.
    /// An Ask whose anchor is no longer drawn gives the keys up and stays
    /// queued. An Ask whose anchor has just come forward takes them when no
    /// other Ask holds them and the address line is closed. Run at the end
    /// of every action and update, so no arm that changes a stack has to.
    pub(crate) fn reconcile_ask_keys(&mut self) {
        if self.asks.is_empty() {
            if !self.asks.shown().is_empty() {
                self.asks.set_shown(Default::default());
            }
            return;
        }
        let drawn: std::collections::BTreeSet<AskAnchor> = self
            .asks
            .anchors()
            .filter(|anchor| self.ask_anchor_drawn(*anchor))
            .collect();
        if self
            .asks
            .focused_anchor()
            .is_some_and(|anchor| !drawn.contains(&anchor))
        {
            self.asks.blur();
        }
        if self.asks.focused().is_none() && !self.omnibar.open {
            let forward = drawn
                .iter()
                .copied()
                .find(|anchor| anchor.member().is_some() && !self.asks.shown().contains(anchor));
            if let Some(anchor) = forward {
                self.asks.focus(anchor);
            }
        }
        if *self.asks.shown() != drawn {
            self.asks.set_shown(drawn);
        }
    }

    /// Where an Ask for `member`'s page opens (D52): on the tile showing it,
    /// else under the bar of the primary window. Decided here, when the Ask
    /// opens, and never moved afterwards; the Ask still answers to `member`
    /// either way, because its kind names the member, not its anchor.
    pub(crate) fn member_ask_anchor(&self, member: Uuid) -> AskAnchor {
        AskAnchor::for_member(Some(member), |member| self.member_tile_open(member), 0)
    }

    /// The person asked for this prompt just now, so it takes the keys (an
    /// Ask a page opens never does). It opens under the bar of the primary
    /// window: the action names no window (Claude's reading, not ruled).
    pub(crate) fn open_window_ask(&mut self, kind: AskKind) -> AskId {
        let anchor = AskAnchor::Window(0);
        let id = self.open_ask(anchor, kind);
        self.asks.focus(anchor);
        id
    }

    /// Ask for a new name for the current session. A second request while
    /// one waits brings that one forward instead of queueing another.
    pub(crate) fn open_rename_ask(&mut self) {
        let session = self.session_id;
        let waiting = self
            .asks
            .iter()
            .find(|ask| matches!(&ask.kind, AskKind::RenameSession(id) if *id == session));
        match waiting.map(|ask| ask.anchor) {
            Some(anchor) => {
                self.asks.focus(anchor);
            },
            None => {
                self.open_window_ask(AskKind::RenameSession(session));
            },
        }
    }

    pub(super) fn ask_action(&mut self, action: AskAction) -> Vec<Effect> {
        match action {
            AskAction::Focus(anchor) => {
                if self.ask_anchor_drawn(anchor) {
                    self.asks.focus(anchor);
                }
                vec![Effect::Redraw]
            },
            AskAction::Insert(text) if self.focused_is_decision() => {
                self.decision_text(text)
            },
            AskAction::Backspace if self.focused_is_decision() => self.backspace_authentication(),
            AskAction::Step(back) => self.step_focused_decision(back),
            AskAction::Insert(text) => self.edit_focused_ask(|ask| ask.line.insert_str(&text)),
            AskAction::Backspace => self.edit_focused_ask(|ask| ask.line.backspace()),
            AskAction::Delete => self.edit_focused_ask(|ask| ask.line.delete()),
            AskAction::Caret(step) => self.edit_focused_ask(|ask| {
                if step < 0 {
                    ask.line.move_left()
                } else {
                    ask.line.move_right()
                }
            }),
            AskAction::Home => self.edit_focused_ask(|ask| ask.line.move_home()),
            AskAction::End => self.edit_focused_ask(|ask| ask.line.move_end()),
            AskAction::Commit => self.commit_focused_ask(),
            AskAction::Reject => self.reject_focused_ask(),
        }
    }

    fn focused_is_decision(&self) -> bool {
        self.asks.focused().is_some_and(|ask| ask.kind.decision().is_some())
    }

    /// Typed text in a decision: a space presses the button the keys are on;
    /// anything else goes into the sign-in draft.
    fn decision_text(&mut self, text: String) -> Vec<Effect> {
        let on_button = self
            .asks
            .focused()
            .and_then(|ask| ask.kind.decision())
            .and_then(|decision| decision.selected())
            .is_some_and(|control| !matches!(control, DecisionControl::Field(_)));
        match self.asks.focused().map(|ask| ask.id) {
            Some(id) if text == " " && on_button => self.commit_decision(id),
            _ => self.insert_authentication(text),
        }
    }

    /// Edit the focused Ask's line. A kind that takes no line ignores typing,
    /// and with no Ask focused nothing happens.
    fn edit_focused_ask(&mut self, edit: impl FnOnce(&mut Ask) -> bool) -> Vec<Effect> {
        let Some(ask) = self.asks.focused_mut() else {
            return Vec::new();
        };
        if !ask.kind.takes_line() {
            return Vec::new();
        }
        if edit(ask) {
            ask.error = None;
        }
        vec![Effect::Redraw]
    }

    /// Enter on the focused Ask: each kind does what the address line did for
    /// its mode, with the Ask's own line. A submission result is dismissed,
    /// and a submission still in flight is cancelled with it, as closing the
    /// address line over it did.
    fn commit_focused_ask(&mut self) -> Vec<Effect> {
        let Some(ask) = self.asks.focused() else {
            return Vec::new();
        };
        let (id, kind, text) = (ask.id, ask.kind.clone(), ask.line.text().to_string());
        match kind {
            AskKind::SmolwebInput(prompt) => self.commit_smolweb_input(id, prompt, text),
            AskKind::SmolwebSubmission(prompt) => self.commit_smolweb_submission(id, prompt, text),
            AskKind::MicronForm(prompt) => self.commit_micron_form(id, prompt, text),
            AskKind::GeminiTrust(prompt) => self.commit_gemini_trust(id, prompt, text),
            AskKind::GeminiIdentity(prompt) => self.commit_gemini_identity(id, prompt),
            AskKind::Decision(_) => self.commit_decision(id),
            AskKind::RenameSession(session) => self.commit_rename_session(id, session, text),
            AskKind::Place(prompt) => self.commit_place_prompt(id, prompt, text),
            AskKind::SmolwebSubmissionResult(_) => {
                self.asks.resolve(id);
                let mut effects = self.perform_ask_rejection(kind.rejection());
                effects.push(Effect::Redraw);
                effects
            },
            _ => Vec::new(),
        }
    }

    /// The next stage of a conversation takes the Ask's place on its anchor:
    /// same id, same queue position, a fresh line, no refusal.
    pub(crate) fn advance_ask(&mut self, id: AskId, kind: AskKind, line: String) {
        if let Some(ask) = self.asks.get_mut(id) {
            ask.kind = kind;
            ask.line.set(line);
            ask.error = None;
        }
    }

    /// The submission Ask that takes a dropped file: the focused one when it
    /// is composing a body, else the first waiting anywhere.
    pub(crate) fn submission_body_ask(
        &self,
    ) -> Option<(AskId, crate::ui::SmolwebSubmissionPrompt)> {
        let body = |ask: &Ask| match &ask.kind {
            AskKind::SmolwebSubmission(prompt)
                if prompt.stage == crate::ui::SmolwebSubmissionStage::Body =>
            {
                Some((ask.id, prompt.clone()))
            },
            _ => None,
        };
        self.asks
            .focused()
            .and_then(body)
            .or_else(|| self.asks.iter().find_map(body))
    }

    fn submission_result_id(&self) -> Option<AskId> {
        self.asks
            .iter()
            .find(|ask| matches!(ask.kind, AskKind::SmolwebSubmissionResult(_)))
            .map(|ask| ask.id)
    }

    /// What a submission came back with. The "sending" result the form or
    /// submission left on its anchor is updated in place; with none (it was
    /// dismissed and so cancelled, or never shown) the result opens on the
    /// submitting tile, or under the bar of the window when that tile is gone.
    pub(crate) fn show_submission_result(
        &mut self,
        source: Option<Uuid>,
        target: String,
        message: String,
    ) {
        let kind = AskKind::SmolwebSubmissionResult(crate::ui::SmolwebSubmissionResult {
            target,
            message,
        });
        match self.submission_result_id() {
            Some(id) => self.advance_ask(id, kind, String::new()),
            None => {
                let anchor =
                    AskAnchor::for_member(source, |member| self.member_tile_open(member), 0);
                self.open_ask(anchor, kind);
            },
        }
    }

    /// Change the words of the open submission result, if one is showing.
    pub(crate) fn set_submission_result_message(&mut self, message: String) {
        if let Some(AskKind::SmolwebSubmissionResult(result)) = self
            .submission_result_id()
            .and_then(|id| self.asks.get_mut(id))
            .map(|ask| &mut ask.kind)
        {
            result.message = message;
        }
    }

    /// Take the submission result away without cancelling anything: the
    /// submission already finished.
    pub(crate) fn close_submission_result(&mut self) {
        if let Some(id) = self.submission_result_id() {
            self.asks.resolve(id);
        }
    }

    /// Whether some pane's workbench shows `member` in a tile.
    pub(crate) fn member_tile_open(&self, member: Uuid) -> bool {
        self.member_placed(member, false)
    }

    /// Whether `member` is in a stack of some pane's workbench (frisket or a
    /// lens), and with `front_only` whether it is that stack's front tab.
    fn member_placed(&self, member: Uuid, front_only: bool) -> bool {
        fn holds(node: &platen::TreeGeometry, member: Uuid, front_only: bool) -> bool {
            match node {
                platen::TreeGeometry::Stack { members, active } if front_only => {
                    members.get(*active) == Some(&member)
                },
                platen::TreeGeometry::Stack { members, .. } => members.contains(&member),
                platen::TreeGeometry::Split { children, .. } => children
                    .iter()
                    .any(|branch| holds(&branch.node, member, front_only)),
            }
        }
        let lenses = self.lenses.iter().flatten();
        self.frisket
            .iter_leaves()
            .chain(lenses.flat_map(|lens| lens.iter_leaves()))
            .any(|(pane, _, _)| {
                self.workbench_for_pane(pane)
                    .and_then(|workbench| workbench.to_arrangement().1)
                    .is_some_and(|geometry| holds(&geometry, member, front_only))
            })
    }

    /// Escape with an Ask focused: remove it and undo what waited on it. With
    /// none focused this does nothing, whatever is pending (D35).
    fn reject_focused_ask(&mut self) -> Vec<Effect> {
        let Some(ask) = self.asks.reject_focused() else {
            return Vec::new();
        };
        let mut effects = self.perform_ask_rejection(ask.kind.rejection());
        effects.push(Effect::Redraw);
        effects
    }

    /// The tile showing `member` closed: every Ask on it is rejected (D35).
    pub(crate) fn reject_asks_on_tile(&mut self, member: Uuid) -> Vec<Effect> {
        self.reject_asks(|asks| asks.close_tile(member))
    }

    /// A window closed: its Asks are rejected as a tile's are.
    pub(crate) fn reject_asks_on_window(&mut self, window: usize) -> Vec<Effect> {
        self.reject_asks(|asks| asks.close_window(window))
    }

    /// A session is being replaced: its tiles' Asks are rejected, and so is
    /// a place question about the place it leaves. A rename (opened by a
    /// refused adoption, for instance) stays: it names its session itself
    /// (Claude's reading, not ruled).
    pub(crate) fn reject_session_asks(&mut self) -> Vec<Effect> {
        self.reject_asks(|asks| asks.close_for_session_change())
    }

    /// Private custody is retired: a place question about a private catalogue
    /// goes, and so does an unfinished protocol conversation, as the Omnibar's
    /// conversation did.
    pub(crate) fn reject_private_asks(&mut self) -> Vec<Effect> {
        self.reject_asks(|asks| {
            asks.close_matching(|ask| match &ask.kind {
                AskKind::Place(crate::ui::PlacePrompt::AdvertiseSite { .. })
                | AskKind::SmolwebInput(_)
                | AskKind::GeminiIdentity(_)
                | AskKind::GeminiTrust(_)
                | AskKind::SmolwebSubmissionResult(_) => true,
                _ => false,
            })
        })
    }

    fn reject_asks(
        &mut self,
        take: impl FnOnce(&mut crate::ask::AskStore) -> Vec<Ask>,
    ) -> Vec<Effect> {
        let removed = take(&mut self.asks);
        let mut effects = Vec::new();
        for ask in removed {
            effects.extend(self.perform_ask_rejection(ask.kind.rejection()));
        }
        effects
    }

    /// Carry out what rejecting an Ask asks of the app.
    pub(crate) fn perform_ask_rejection(&mut self, rejection: AskRejection) -> Vec<Effect> {
        match rejection {
            AskRejection::FailContent {
                node,
                awaiting,
                reason,
            } => {
                if self.content.get(node) != Some(&awaiting) {
                    return Vec::new();
                }
                self.content.note_failed(node, reason.to_string());
                self.events.push(AppEvent::ContentState {
                    node,
                    state: format!("failed: {reason}"),
                });
                vec![Effect::CloseContent { node }]
            },
            AskRejection::CancelSubmission => self
                .active_smolweb_submission
                .take()
                .filter(|request| self.micron_submission_sources.remove(request).is_some())
                .map(|request| vec![Effect::CancelMicronSubmission { request }])
                .unwrap_or_default(),
            // The page that asked is answered as a dismissal, as Escape on
            // the old card answered it: nothing is granted, denied or kept.
            AskRejection::DismissPermission(request) => vec![
                Effect::AnswerPermissionRequest {
                    request,
                    answer: inker::PermissionAnswer::Dismiss,
                    retention: crate::web_policy::PermissionRetention::OneShot,
                },
                Effect::Redraw,
            ],
            AskRejection::CancelAuthentication(request) => vec![
                Effect::AnswerAuthenticationRequest {
                    request,
                    credentials: None,
                    remember_for_process: false,
                },
                Effect::Redraw,
            ],
            AskRejection::Nothing => Vec::new(),
        }
    }
}

#[cfg(test)]
#[path = "ask_arms_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ask_arms_openers_tests.rs"]
mod openers_tests;

#[cfg(test)]
#[path = "ask_arms_window_tests.rs"]
mod window_tests;

#[cfg(test)]
#[path = "ask_arms_member_tests.rs"]
mod member_tests;

#[cfg(test)]
#[path = "ask_arms_hidden_tests.rs"]
mod hidden_tests;
