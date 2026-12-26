use tabard::theme::choice::ThemeChoice;

use super::*;

impl SharedApplicationSettingsOwner {
    pub fn apply_theme_choice(&self, choice: ThemeChoice) -> Result<(), SettingsError> {
        self.commit(APPEARANCE, |provider| provider.apply_theme_choice(choice))
    }

    pub fn change_filter_lists(
        &self,
        command: &crate::filter_lists::Command,
    ) -> Result<(), SettingsError> {
        self.change(FILTER_LISTS, |settings| command.change(settings))
    }

    pub fn change_network(&self, command: &crate::network::Command) -> Result<(), SettingsError> {
        self.change(NETWORK, |settings| command.change(settings))
    }

    fn change(
        &self,
        domain: &str,
        change: impl FnOnce(&mut ApplicationSettings) -> Result<(), String>,
    ) -> Result<(), SettingsError> {
        self.commit(domain, |provider| {
            let mut candidate = provider.current_write_base()?;
            let refused = |message| SettingsError::InvalidValue {
                setting_id: domain.into(),
                message,
            };
            change(&mut candidate).map_err(refused)?;
            provider.save_candidate(&candidate)?;
            provider.settings = candidate;
            Ok(())
        })
    }

    fn commit(
        &self,
        domain: &str,
        change: impl FnOnce(&mut ApplicationSettingsProvider) -> Result<(), SettingsError>,
    ) -> Result<(), SettingsError> {
        let mut state = self.inner.borrow_mut();
        observe_durable_settings(&mut state)?;
        let next = next_revision(&state, domain)?;
        let (update_id, requested) = state.request(domain);
        if let Err(error) = change(&mut state.provider) {
            state.emit(
                diagnostic_kind_for_error(&error),
                update_id,
                state.revisions.get(domain).copied(),
                requested.map(|reference| (CauseRelation::TriggeredBy, reference)),
            );
            return Err(error);
        }
        state.revisions.insert(domain.into(), next);
        let committed = state.emit(
            DiagnosticKind::SettingsCommitted,
            update_id,
            Some(next),
            requested.map(|reference| (CauseRelation::CommittedBy, reference)),
        );
        state.advance_revision(domain, next, update_id, committed);
        Ok(())
    }
}

#[cfg(test)]
#[path = "typed_tests.rs"]
mod tests;
