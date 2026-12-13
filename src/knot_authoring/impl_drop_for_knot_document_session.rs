// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Drop for KnotDocumentSession {
    fn drop(&mut self) {
        if self.runner.state().editor.is_dirty()
            && !matches!(
                self.runner.state().status,
                AuthoringStatus::Revoked | AuthoringStatus::Unavailable
            )
        {
            self.keep_checkpoint("dirty-close");
        }
        let _ = self.hub.commands.send(HubCommand::Unregister {
            registration: self.registration,
        });
    }
}
