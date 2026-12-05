// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl PrimaryPressAdmissionHost for Shell {
    fn pointer_open_mere(&self, slot: usize) { self.open_window_mere(slot); }

    fn pointer_window_caption(&mut self, command: cambium_rootstock::WindowCommand) {
        if let Some(window) = self.window.as_ref() {
            let _ = self
                .proxy
                .send_event(crate::shell::ShellEvent::WindowCaption(
                    window.id(),
                    command,
                ));
        }
    }

    fn pointer_press_action(&mut self, action: Action) {
        self.act(action);
    }
    fn pointer_context_link(&mut self, hit: crate::surface::HitResult) -> Option<String> {
        let crate::surface::SurfaceKind::Content(node) = hit.kind else {
            return None;
        };
        self.document_link_at(node, hit.id, hit.local).flatten()
    }

    fn pointer_omnibar_open(&self) -> bool {
        self.app.omnibar.open
    }
    fn pointer_retire_primary_pointers(&mut self) {
        self.pointer_cancel_primary_content();
    }
}
