use super::*;
impl App {
    /// A program can ask the owner to offer a write; the program cannot
    /// supply the user's confirmation of a particular pinned destination.
    pub(super) fn program_action(&mut self, action: Action) -> Vec<Effect> {
        let effects = self.update(action);
        #[cfg(feature = "authoring")]
        let effects = effects
            .into_iter()
            .map(|mut effect| {
                if let Effect::ClipToNotebook(request) = &mut effect {
                    request.review = true;
                }
                effect
            })
            .collect();
        effects
    }

    pub(crate) fn workflow_dispatch(
        &mut self,
        action: Action,
        out: &mut Vec<Effect>,
    ) -> Result<(), String> {
        let start = self.events.len();
        out.extend(self.program_action(action));
        if let Some(error) = self
            .events
            .iter()
            .skip(start)
            .find_map(|event| match event {
                AppEvent::PackRefused(why) => Some(why.clone()),
                AppEvent::InteractionMissed { target, .. } => Some(target.clone()),
                _ => None,
            })
        {
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn control_request(&mut self, id: String) -> Vec<Effect> {
        if id.starts_with("workflow:") || id.starts_with("circuit:") {
            return self.workflow_request(&id);
        }
        if id.starts_with("bound:") {
            return self.dispatch_binding(&id).unwrap_or_else(|| {
                self.record_event(crate::observe::AppEvent::PackRefused(
                    "Target changed or unavailable".into(),
                ));
                vec![Effect::Redraw]
            });
        }
        match self.surface_action(&id) {
            Some(action) => self.update(action),
            None => {
                self.record_event(crate::observe::AppEvent::PackRefused(format!(
                    "Command unavailable: {id}"
                )));
                vec![Effect::Redraw]
            },
        }
    }
}
