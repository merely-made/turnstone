// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A kept copy tile with no text held asks the resident that kept the page
//! for it again (synthesis plan D61). One read runs for each internal address
//! however many tiles wait on it (`KeptCopies::wait`); a waiting tile stays
//! requested, as for a retained clip read, and is spawned when the answer
//! arrives, with the text or with the lines that say why there is none.

use super::*;
use crate::kept_copies::Shown;
use crate::resident_graph::{KeptCopy, Unread};

impl Shell {
    /// The document for the kept copy at `url`: the text held, or the reason
    /// the read that just answered for `node` gave none. With neither, `node`
    /// waits for the resident (a read is started when none is running) and
    /// there is no document yet.
    pub(super) fn kept_copy_document(
        &mut self,
        node: uuid::Uuid,
        url: &str,
        target: &crate::kept_copies::Target,
    ) -> Option<inker::EngineDocument> {
        if let Some(copy) = self.app.kept_copies.get(url) {
            return Some(crate::kept_copies::document(url, Shown::Copy(copy)));
        }
        if let Some(unread) = self.app.kept_copies.serve(url, node) {
            return Some(crate::kept_copies::document(url, Shown::Unread(unread)));
        }
        if self.app.kept_copies.wait(url, node) {
            let proxy = self.proxy.clone();
            let address = url.to_owned();
            let started = crate::resident_graph::read_kept_copy(
                target.domain.clone(),
                target.address.clone(),
                target.version.clone(),
                move |result| {
                    let _ = proxy.send_event(ShellEvent::KeptCopyRead(address, result));
                },
            );
            if let Err(reason) = started {
                self.app
                    .kept_copies
                    .settle(url, Err(Unread::Unreached(reason)));
                self.app.kept_copies.finish(url);
                return self
                    .app
                    .kept_copies
                    .serve(url, node)
                    .map(|unread| crate::kept_copies::document(url, Shown::Unread(unread)));
            }
        }
        None
    }

    /// The resident answered for the kept copy at `address`: hold the text or
    /// remember why there is none, and spawn every tile still waiting on it.
    pub(super) fn finish_kept_copy_read(
        &mut self,
        address: String,
        result: Result<KeptCopy, Unread>,
    ) {
        self.app.kept_copies.settle(&address, result);
        for node in self.app.kept_copies.finish(&address) {
            let current = self
                .app
                .graph_runtimes
                .graph_containing_member(node)
                .and_then(|graph| self.app.graph_runtimes.canvas(graph))
                .is_some_and(|canvas| crate::browse::still_current(canvas, node, &address));
            if current {
                self.run_effects(vec![crate::action::Effect::SpawnContent {
                    node,
                    url: address.clone(),
                }]);
            }
        }
    }
}
