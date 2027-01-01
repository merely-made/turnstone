//! Local, one-use offers are attached to the same retained editor whose
//! Save command carries its original Chirograph target and base token.
use super::*;

impl AuthoringState {
    fn editable_offer(&self) -> bool {
        self.offer_wake.is_some()
            && self.opened_version.is_none()
            && self.status == AuthoringStatus::Current
    }

    fn offer_selection(&mut self) {
        if !self.editable_offer() || self.draft.active() {
            return;
        }
        let Some(wake) = self.offer_wake.clone() else {
            return;
        };
        self.offer_warning = self
            .draft
            .share_editor(
                &self.editor,
                ostiary::app_admission::configured_app_endpoint(),
                crate::identity::CUSTODY_APP,
                crate::identity::app_declaration(),
                wake,
            )
            .err();
    }
}

pub(super) fn offer_button(state: &AuthoringState) -> Option<AuthoringView> {
    (state.editable_offer() && !state.draft.active()).then(|| {
        Box::new(
            button(
                "Offer selection once",
                |s: &mut AuthoringState, _: PointerClick| {
                    s.offer_selection();
                },
            )
            .attr("class", "knot-offer"),
        ) as AuthoringView
    })
}

pub(super) fn controls(state: &AuthoringState) -> Option<AuthoringView> {
    if let Some(message) = &state.offer_warning {
        return Some(Box::new(el("p", message.clone()).attr("role", "alert")));
    }
    if !state.draft.active() && state.draft.message().is_empty() {
        return None;
    }
    let review = knot::live_drafts::view(&state.draft, |s: &mut AuthoringState, act| {
        let editable = s.editable_offer();
        s.draft.act_editor(act, &s.editor, editable);
    });
    Some(Box::new(
        el("div", review).attr("class", "knot-live-review"),
    ))
}

impl KnotDocumentSession {
    pub(super) fn poll_offered_selection(&mut self) -> bool {
        if !self.runner.state().draft.active() {
            return false;
        }
        // The wake for a tool can race a saved revision or a revoked route.
        // Consume owner events before deciding on any pending request.
        self.drain_hub_events();
        let mut applied = false;
        let mut redraw = false;
        self.runner.update(|s| {
            let editable = s.editable_offer();
            let previous = s.draft.message().to_owned();
            applied = s.draft.poll_editor(&mut s.editor, editable);
            redraw = !s.draft.active() || s.draft.message() != previous;
            if applied {
                s.derived = None;
                s.citations = None;
            }
        });
        if applied {
            self.observe_checkpoint_edit();
        }
        applied || redraw
    }
}
