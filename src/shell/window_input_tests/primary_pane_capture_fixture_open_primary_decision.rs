// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl PrimaryPaneCaptureFixture {
    pub(super) fn open_primary_decision(
        &mut self,
    ) -> crate::user_agent_decision::UserAgentRequestKey {
        use crate::user_agent_decision::{PendingUserAgentDecision, UserAgentRequestKey};
        let request =
            UserAgentRequestKey::new(self.content.nodes[0], inker::UserAgentRequestId::new(71));
        self.content.app.open_ask(
            crate::ask::AskAnchor::Tile(request.node),
            crate::ask::AskKind::Decision(crate::ask::DecisionAsk::new(
                PendingUserAgentDecision::Permission {
                    request,
                    origin: "https://upper.test".into(),
                    descriptors: vec![inker::PermissionDescriptor::Camera],
                },
            )),
        );
        request
    }

    pub(super) fn press_primary_on_asking_tile(&mut self) {
        use super::super::super::input::{PrimaryPointerHost, reject_primary_modal_press};
        // Begin after chrome.click returned no intent. Use the actual shared
        // UA predicate/return branch, on the page of the tile that has the Ask.
        let position = self.content.position(0);
        let position = (position.x, position.y);
        self.pointer_window_mouse(
            None,
            (-100.0, -100.0),
            PointerPhase::Down,
            Some(inker::MouseButton::Middle),
        );
        assert!(reject_primary_modal_press(self, position));
    }
}
