use super::*;

impl Shell {
    pub(super) fn idle_diagnosis(&mut self) -> IdleDiagnosis {
        let _ = self.pump_visible_documents();
        let mut unsettled_sessions = self
            .content_sessions
            .pool
            .pending_contents()
            .map(|key| key.session())
            .collect::<Vec<_>>();
        unsettled_sessions.sort_unstable();
        unsettled_sessions.dedup();
        IdleDiagnosis {
            pending_fetches: self.pending_fetches.any_in_flight(),
            requested_content: self.app.content.any_requested(),
            graph_settling: self.app.graph_runtimes.is_settling(),
            unsettled_sessions,
        }
    }
}
