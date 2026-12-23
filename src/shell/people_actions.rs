use super::*;
use crate::action::PeopleCommand;

#[cfg(not(feature = "authoring"))]
impl Shell {
    pub(super) fn run_people_command(&mut self, _: PeopleCommand) {
        self.app
            .note_retained_clip_refusal("This build cannot share with chosen people".into());
    }
}

#[cfg(feature = "authoring")]
mod cards {
    use std::path::{Path, PathBuf};

    use super::super::clip_actions::{now_ms, online_folder, pick, scenario_clip_folder};
    use super::*;
    use crate::graph_coop::{guest, live_link::LiveLink};
    use crate::knot_authoring::{CARD_EXTENSION, ForPeople, ReaderKeys, add_card};
    use crate::settings_provider::NAME_FIRST;

    const LOCKED: &str = "Unlock your profile first";

    fn dialog(title: &str) -> rfd::FileDialog {
        rfd::FileDialog::new()
            .set_title(title)
            .add_filter("Key card", &[CARD_EXTENSION])
    }

    /// The card file a scripted run uses in place of the file dialogs.
    fn scripted() -> Option<PathBuf> {
        scenario_clip_folder()?;
        std::env::var_os("TURNSTONE_SCENARIO_KEY_CARD").map(Into::into)
    }

    fn named(cards: &Path, suggested: &Path) -> Option<String> {
        let name = suggested.file_stem()?.to_string_lossy().into_owned();
        if scripted().is_some() {
            return Some(name);
        }
        dialog("Whose key card is this?")
            .set_directory(cards)
            .set_file_name(format!("{name}.{CARD_EXTENSION}"))
            .save_file()
            .and_then(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
    }

    impl Shell {
        pub(in crate::shell) fn run_people_command(&mut self, command: PeopleCommand) {
            let done = match command {
                PeopleCommand::SaveMyCard => self.save_my_card(),
                PeopleCommand::AddCard => self.add_card(),
                PeopleCommand::ShareClip => self.chosen_people().map(|people| {
                    if let Some(people) = people {
                        self.share_clip_with(Some(&people));
                    }
                }),
                PeopleCommand::ShareFolder => self.chosen_people().map(|people| {
                    if let Some(people) = people {
                        self.share_folder_with(Some(&people));
                    }
                }),
                PeopleCommand::ShareInvitation => self.share_invitation(),
                PeopleCommand::JoinGraph => self.join_graph(),
            };
            if let Err(error) = done {
                self.app.note_retained_clip_refusal(error);
            }
        }

        fn note_key_card(&mut self, state: &'static str, path: &Path) {
            let path = path.display().to_string();
            self.app
                .note(crate::observe::AppEvent::KeyCard { state, path });
        }

        fn cards_folder(&self) -> Result<PathBuf, String> {
            let folder = self.app.data_root.join("people");
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            Ok(folder)
        }

        fn save_my_card(&mut self) -> Result<(), String> {
            let settings = ApplicationSettingsProvider::load(&self.app.data_root)
                .map_err(|error| error.to_string())?;
            let name = settings.settings().device_label.clone();
            let identity = self.app.identity.as_ref().ok_or(LOCKED)?;
            let card = identity.key_card(name).map_err(|error| {
                let unnamed = error.contains("no device name");
                unnamed.then(|| NAME_FIRST.into()).unwrap_or(error)
            })?;
            let picked = scripted().or_else(|| {
                dialog("Save my key card")
                    .set_file_name(format!("my key card.{CARD_EXTENSION}"))
                    .save_file()
            });
            if let Some(path) = picked {
                card.write(&path)?;
                self.note_key_card("saved", &path);
            }
            Ok(())
        }

        fn add_card(&mut self) -> Result<(), String> {
            let cards = self.cards_folder()?;
            let picked = scripted().or_else(|| dialog("Add someone's key card").pick_file());
            let Some(file) = picked else { return Ok(()) };
            let Some(name) = named(&cards, &file) else {
                return Ok(());
            };
            let kept = add_card(&cards, &name, &file)?;
            self.note_key_card("added", &kept);
            Ok(())
        }

        fn share_invitation(&mut self) -> Result<(), String> {
            let author = self.app.identity.clone().ok_or(LOCKED)?;
            let signing = self.clip_signing.clone().ok_or(LOCKED)?;
            let exported = match scenario_clip_folder() {
                Some(_) => std::env::var_os("TURNSTONE_SCENARIO_INVITATION").map(PathBuf::from),
                None => pick("Choose the invitation folder that Co-op wrote"),
            };
            let Some(exported) = exported else {
                return Ok(());
            };
            let live = LiveLink::exported(&exported)?;
            if let Some(online) = online_folder() {
                self.check_shared(live.share(&signing, author.as_ref(), &online, now_ms()));
            }
            Ok(())
        }

        fn join_graph(&mut self) -> Result<(), String> {
            let address =
                crate::shell::drive::focused_node(&self.app).and_then(|node| self.address_of(node));
            let live = address
                .and_then(|address| self.pending_fetches.live_link(&address))
                .ok_or("Open an invitation link first, then join from its page")?;
            let graph = live.keep(&self.app.data_root.join(guest::KEPT_FOLDER))?;
            self.act(Action::SummonContributedPane {
                kind: crate::panes::PaneKindId::new(guest::PANE_KIND),
                source: guest::kept_source(graph),
            });
            Ok(())
        }

        fn address_of(&self, node: uuid::Uuid) -> Option<String> {
            let runtimes = &self.app.graph_runtimes;
            let canvas = runtimes.canvas(runtimes.graph_containing_member(node)?)?;
            let (_, node) = canvas.graph().get_node_by_id(node)?;
            Some(node.url().to_string())
        }

        fn chosen_people(&self) -> Result<Option<ForPeople>, String> {
            let author = self.app.identity.as_ref().ok_or(LOCKED)?;
            let cards = self.cards_folder()?;
            let picked = match scripted() {
                Some(card) => Some(vec![cards.join(card.file_name().unwrap_or_default())]),
                None => dialog("Choose who can open it")
                    .set_directory(&cards)
                    .pick_files(),
            };
            picked
                .map(|picked| ForPeople::on_cards(author.as_ref(), &picked))
                .transpose()
        }
    }
}
