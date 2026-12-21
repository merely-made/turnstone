use super::App;
use crate::action::{Action, Effect};
use crate::panes::{PaneId, PaneKindId, SessionId, kind};
use crate::place::catalogue::CatalogueAction as SiteAction;
use crate::ui::PlacePrompt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Prompt {
    Place(PlacePrompt),
    Rename,
}

impl Prompt {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Rename => "Rename session",
            Self::Place(prompt) => prompt.hint(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sheet {
    pub(crate) id: uuid::Uuid,
    pub(crate) pane: PaneId,
    pub(crate) prompt: Prompt,
    session: SessionId,
    generation: Option<u64>,
}

impl App {
    pub(super) fn request_sheet(&mut self, prompt: Prompt) -> Vec<Effect> {
        let effects = self.summon_pane(PaneKindId::new(kind::COMMS));
        if let Some(pane) = self.active_pane
            && matches!(
                self.pane_content(pane),
                Some(crate::panes::PaneContent::Comms)
            )
        {
            self.sheet = Some(Sheet {
                id: uuid::Uuid::new_v4(),
                pane,
                session: self.session_id,
                generation: self.place.generation(),
                prompt,
            });
            self.focus = crate::surface::FocusTarget::Pane(pane);
        }
        effects
    }

    pub(super) fn answer_sheet(&mut self, id: uuid::Uuid, text: Option<String>) -> Vec<Effect> {
        let Some(sheet) = self.sheet.filter(|sheet| sheet.id == id) else {
            return vec![Effect::Redraw];
        };
        self.sheet = None;
        let Some(text) = text else {
            return vec![Effect::Redraw];
        };
        if sheet.session != self.session_id
            || self.active_pane != Some(sheet.pane)
            || !matches!(
                self.pane_content(sheet.pane),
                Some(crate::panes::PaneContent::Comms)
            )
        {
            return vec![Effect::Redraw];
        }
        let Prompt::Place(prompt) = sheet.prompt else {
            return self.update(Action::RenameSession {
                id: sheet.session,
                name: text,
            });
        };
        if sheet.generation != self.place.generation() {
            return self.refuse_place("This place has changed. Open the prompt again.");
        }
        let text = text.trim().to_owned();
        let action = match prompt {
            PlacePrompt::AdvertiseSite {
                subject,
                expected_address,
                visibility,
            } => Action::Catalogue(SiteAction::CommitSiteAdvertisement {
                subject,
                expected_address,
                visibility,
                abstract_text: text,
            }),
            PlacePrompt::FoundPlace => Action::FoundPlace { name: text },
            PlacePrompt::ExportCard => Action::ExportPlaceCard { path: text },
            PlacePrompt::RefreshContact => Action::RefreshPlaceContact { path: text },
            PlacePrompt::OfferPrekey => Action::OfferPlacePrekey { path: text },
            PlacePrompt::Invite | PlacePrompt::InviteReader => {
                match crate::place::split_invite_lifetime(&text) {
                    Ok((path, lifetime_ms)) => Action::InviteToPlace {
                        path: path.to_string(),
                        access: if prompt == PlacePrompt::Invite {
                            crate::place::PlaceInviteAccess::Writer
                        } else {
                            crate::place::PlaceInviteAccess::Reader
                        },
                        lifetime_ms,
                    },
                    Err(reason) => {
                        return self.refuse_place(reason);
                    },
                }
            },
            PlacePrompt::Join => Action::JoinPlaceFile { path: text },
            PlacePrompt::SendMessage => match self.place.binding() {
                Some(binding) => Action::SendPlaceMessage {
                    channel: binding.default_channel.clone(),
                    body: text,
                },
                None => {
                    let mut fx = self.refuse_place("this session is not in a place");
                    fx.push(Effect::Redraw);
                    return fx;
                },
            },
        };

        let mut effects = self.update(action);
        effects.push(Effect::Redraw);
        effects
    }
}

#[cfg(test)]
impl App {
    pub(super) fn enter_sheet(&mut self, text: Option<&str>) -> Vec<Effect> {
        let id = self.sheet.expect("expected a prompt").id;
        self.update(Action::AnswerSheet {
            id,
            text: text.map(str::to_owned),
        })
    }
}

#[test]
fn cancelled_or_superseded_prompts_cannot_submit() {
    let mut app = App::test_stub();
    app.update(Action::BeginRenameSession);
    let first = app.sheet.unwrap();
    app.update(Action::BeginFoundPlace);
    let next = app.sheet.unwrap();
    assert_ne!(first.id, next.id);
    assert_eq!(
        app.update(Action::AnswerSheet {
            id: first.id,
            text: Some("late".into())
        }),
        vec![Effect::Redraw]
    );
    assert_eq!(app.sheet, Some(next));
    app.enter_sheet(None);
    assert!(app.sheet.is_none());
    assert!(!app.omnibar.open);
}
