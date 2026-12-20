use super::*;

impl ShellServices {
    pub fn chrome(&self) -> &ShellChromeConfig {
        &self.chrome
    }

    pub fn set_chrome(&mut self, chrome: ShellChromeConfig) {
        self.transcript.set_retention(chrome.transcript_retention);
        self.chrome = chrome;
    }

    pub fn providers(&self) -> &ShellProviderRegistry {
        &self.providers
    }

    pub fn providers_mut(&mut self) -> &mut ShellProviderRegistry {
        &mut self.providers
    }

    pub fn transcript(&self) -> &ShellTranscript {
        &self.transcript
    }

    pub fn begin_omnibar(&mut self, target: ContextSnapshot) {
        self.omnibar_context = Some(target);
    }

    pub fn close_omnibar(&mut self) {
        self.omnibar_context = None;
    }

    pub fn record_omnibar(
        &mut self,
        input: ShellInput,
        intent: ShellIntent,
        fallback_target: ContextSnapshot,
        privacy: EntryPrivacy,
    ) -> ShellEntryId {
        let target = self.omnibar_context.unwrap_or(fallback_target);
        self.omnibar_context = None;
        self.transcript.record(input, intent, target, privacy)
    }

    pub fn complete(&mut self, id: ShellEntryId, outcome: ShellOutcome) -> bool {
        self.transcript.complete(id, outcome)
    }

    pub fn repeat(&mut self, id: ShellEntryId) -> Option<(ShellEntryId, ShellReplay)> {
        let replay = self.transcript.replay(id)?;
        let repeated = self.transcript.record(
            replay.input.clone(),
            replay.intent.clone(),
            replay.target,
            replay.privacy,
        );
        Some((repeated, replay))
    }

    pub fn request_target(&mut self, id: ShellEntryId) -> bool {
        let Some(entry) = self.transcript.entry(id) else {
            return false;
        };
        self.requested_context = Some(entry.target);
        true
    }

    pub fn take_requested_context(&mut self) -> Option<ContextSnapshot> {
        self.requested_context.take()
    }
}
