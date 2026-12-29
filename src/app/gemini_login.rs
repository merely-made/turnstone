use crate::action::{Action, Effect};
use crate::gemini_identity::LoginChoice;
use crate::observe::AppEvent;
use crate::surface::FocusTarget;
use crate::ui::{GeminiLoginPrompt, OmnibarMode, OmnibarState, Suggestion};

use super::App;

impl App {
    pub(super) fn gemini_persona(&self) -> Option<[u8; 32]> {
        use identity::IdentityProvider as _;
        self.identity
            .as_ref()
            .map(|root| root.persona_public_key().to_bytes())
    }

    pub(super) fn import_gemini_login(&mut self) -> Vec<Effect> {
        let OmnibarMode::GeminiIdentity(input) = self.omnibar.mode.clone() else {
            return vec![Effect::Redraw];
        };
        let Some(root) = &self.identity else {
            return vec![Effect::Redraw];
        };
        let current = self
            .graph_runtimes
            .graph_containing_member(input.node)
            .and_then(|graph| self.graph_runtimes.canvas(graph))
            .is_some_and(|canvas| {
                crate::browse::still_current(canvas, input.node, &input.requested_url)
            });
        if !self.omnibar.open || !current || input.persona != self.gemini_persona() {
            return vec![Effect::Redraw];
        }
        let Ok(origin) = crate::gemini_identity::capsule_origin(&input.identity_url) else {
            return vec![Effect::Redraw];
        };
        let result = crate::gemini_identity::pick_login(&origin).and_then(|pair| {
            pair.map(|pair| self.gemini_identities.import_login(root, &origin, pair))
                .transpose()
        });
        match result {
            Ok(Some(_)) => self.update(Action::OmnibarCommitRow(1)),
            Ok(None) => vec![Effect::Redraw],
            Err(reason) => {
                self.events.push(AppEvent::GeminiLoginNotKept {
                    origin,
                    reason: reason.clone(),
                });
                self.omnibar.suggestions.push(Suggestion::Prompt(reason));
                vec![Effect::Redraw]
            },
        }
    }

    /// Asks which login to keep when two machines each made one for this capsule while
    /// apart (machine joining D25). Esc leaves them as they are until the app next starts.
    pub(crate) fn ask_which_gemini_login(&mut self, url: &str) {
        if self.omnibar.open {
            return;
        }
        let Some(root) = &self.identity else {
            return;
        };
        if let Some(choice) = self.gemini_identities.login_choice(root.as_ref(), url) {
            self.open_gemini_login(choice);
        }
    }

    pub(crate) fn open_gemini_login(&mut self, choice: LoginChoice) {
        let Some(persona) = self.gemini_persona() else {
            return;
        };
        self.events.push(AppEvent::GeminiLoginChoiceAsked {
            origin: choice.origin.clone(),
            logins: choice.others.len() + 1,
        });
        let target = self.fallback_shell_context();
        self.shell.begin_omnibar(target);
        self.omnibar = OmnibarState {
            open: true,
            mode: OmnibarMode::GeminiLogin(GeminiLoginPrompt {
                persona,
                origin: choice.origin,
                in_use: choice.in_use,
                others: choice.others,
            }),
            ..Default::default()
        };
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
    }

    pub(super) fn commit_gemini_login(&mut self) -> Vec<Effect> {
        match self.omnibar.selection().cloned() {
            Some(Suggestion::Act {
                action: action @ Action::KeepGeminiLogin { .. },
                ..
            }) => self.update(action),
            _ => vec![Effect::Redraw],
        }
    }

    /// Keeps one login and reloads the page when it is not the one the page was read with.
    pub(super) fn keep_gemini_login(
        &mut self,
        origin: String,
        public_key: [u8; 32],
    ) -> Vec<Effect> {
        // A queued command must not choose for another origin, another persona,
        // or a question already dismissed with Esc.
        let OmnibarMode::GeminiLogin(input) = &self.omnibar.mode else {
            return vec![Effect::Redraw];
        };
        if !self.omnibar.open
            || input.origin != origin
            || Some(input.persona) != self.gemini_persona()
            || (input.in_use != public_key && !input.others.contains(&public_key))
        {
            return vec![Effect::Redraw];
        }
        let changed = input.in_use != public_key;
        let kept = match &self.identity {
            Some(root) => self
                .gemini_identities
                .keep_login(root.as_ref(), &origin, public_key),
            None => Err(crate::denizen::PENDING_IDENTITY.to_string()),
        };
        let reload = changed && kept.is_ok();
        self.events.push(match kept {
            Ok(()) => AppEvent::GeminiLoginKept { origin },
            Err(reason) => AppEvent::GeminiLoginNotKept { origin, reason },
        });
        let mut effects = self.close_omnibar();
        if reload {
            effects.extend(self.update(Action::Reload));
        }
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stale_or_invented_answer_cannot_replace_a_login() {
        let mut app = App::test_stub();
        let origin = "gemini://capsule.test".to_string();
        let choose = |site, key| Action::KeepGeminiLogin {
            origin: site,
            public_key: key,
        };
        app.open_gemini_login(LoginChoice {
            origin: origin.clone(),
            in_use: [1; 32],
            others: vec![[2; 32]],
        });
        app.update(choose("gemini://different.test".into(), [1; 32]));
        app.update(choose(origin.clone(), [3; 32]));
        assert!(app.omnibar.open);
        let OmnibarMode::GeminiLogin(input) = &mut app.omnibar.mode else {
            panic!()
        };
        input.persona[0] ^= 1;
        app.update(choose(origin, [2; 32]));
        assert!(app.omnibar.open);
        assert!(
            !app.take_events()
                .into_iter()
                .any(|e| matches!(e, AppEvent::GeminiLoginKept { .. }))
        );
    }

    #[test]
    fn a_capsule_with_two_logins_asks_which_to_keep_and_keeps_the_one_chosen() {
        let mut app = App::test_stub();
        let origin = "gemini://capsule.test".to_string();
        app.open_gemini_login(LoginChoice {
            origin: origin.clone(),
            in_use: [1; 32],
            others: vec![[2; 32]],
        });
        let kept: Vec<_> = app
            .omnibar
            .suggestions
            .iter()
            .filter_map(|row| match row {
                Suggestion::Act {
                    action: Action::KeepGeminiLogin { public_key, .. },
                    ..
                } => Some(*public_key),
                _ => None,
            })
            .collect();
        assert_eq!(kept, vec![[1; 32], [2; 32]]);
        assert!(matches!(
            app.omnibar.selection(),
            Some(Suggestion::Act {
                action: Action::KeepGeminiLogin { public_key, .. },
                ..
            }) if *public_key == [1; 32]
        ));

        app.update(Action::OmnibarCommit);
        assert!(!app.omnibar.open);
        let described: Vec<_> = app
            .take_events()
            .into_iter()
            .map(|event| event.describe())
            .collect();
        assert!(described.contains(&format!("gemini-login-choice-asked {origin} logins=2")));
        assert!(described.contains(&format!("gemini-login-kept {origin}")));
    }
}
