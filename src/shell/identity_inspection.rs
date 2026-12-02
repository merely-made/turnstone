// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

impl Shell {
    pub(super) fn finish_identity_error(
        &mut self,
        request: crate::identity_inspection::SourceRequest,
        error: &str,
    ) {
        let report = crate::identity_inspection::Report {
            request: request.request,
            generation: request.generation,
            pane: request.pane,
            graph: format!(
                "urn:mere:kept-source:{}",
                eidetic::Hash::of(request.source.key.annotation_manifest.as_bytes()).to_hex()
            ),
            source: request.source,
            offline: self.network_offline,
            summary: format!("Identity inspection could not continue: {error}"),
            pairs: Vec::new(),
        };
        let effects = self
            .app
            .apply_update(Update::KeptIdentityInspectionFinished(report));
        self.run_effects(effects);
    }

    pub(super) fn start_identity_inspection(
        &mut self,
        request: crate::identity_inspection::SourceRequest,
        result: Result<crate::identity_inspection::Inputs, String>,
    ) {
        if request.generation != self.app.source_capture_generation
            || !self.app.admits_kept_identity(request.pane, &request.source)
            || !self
                .app
                .kept_identity_report(request.pane, &request.source)
                .is_some_and(|report| report.request == request.request)
        {
            return;
        }
        let inputs = match result {
            Ok(inputs) => inputs,
            Err(error) => {
                self.finish_identity_error(request, &error);
                return;
            },
        };
        let sender = self.identity_tx.clone();
        let proxy = self.proxy.clone();
        let wake: armillary::Wake = Arc::new(move || {
            let _ = proxy.send_event(crate::shell::ShellEvent::ActorWake);
        });
        crate::identity_worker::spawn(
            inputs,
            self.network_offline,
            self.client_limits,
            self.identity_transport.clone(),
            self.trail_handle.clone(),
            sender,
            wake,
        );
    }
}
