// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::ShellEvent;
use std::sync::mpsc::{Receiver, SendError, Sender, channel};

#[derive(Clone)]
pub struct ShellEventProxy {
    wake: winit::event_loop::EventLoopProxy,
    sender: Sender<ShellEvent>,
}

impl ShellEventProxy {
    pub fn channel(wake: winit::event_loop::EventLoopProxy) -> (Self, Receiver<ShellEvent>) {
        let (sender, receiver) = channel();
        (Self { wake, sender }, receiver)
    }

    pub(super) fn resident_graph_provider(
        &self,
        wake: armillary::Wake,
        linked_routes: crate::resident_graph::LinkedRoutes,
    ) -> crate::resident_graph::ResidentGraphProvider {
        use std::sync::Arc;

        let address_proxy = self.clone();
        let revision_proxy = self.clone();
        let kept_proxy = self.clone();
        crate::resident_graph::ResidentGraphProvider::new(
            wake,
            Arc::new(move |address| {
                let _ = address_proxy.send_event(ShellEvent::ResidentAddressAccepted(address));
            }),
            Arc::new(move |copy| {
                let _ = kept_proxy.send_event(ShellEvent::OpenKeptCopy(copy));
            }),
            Arc::new(move |source| {
                let _ = revision_proxy.send_event(ShellEvent::SaveResidentRevision(source));
            }),
            linked_routes,
        )
    }

    pub fn send_event(&self, event: ShellEvent) -> Result<(), SendError<ShellEvent>> {
        self.sender.send(event)?;
        self.wake.wake_up();
        Ok(())
    }
}
