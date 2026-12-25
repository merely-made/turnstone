use super::Shell;
use crate::communities::{Event, Keeper, Note, Report, open_here, opened, told};
use crate::denizen::now_ms;
use crate::place::PlaceState;
use crate::shared_sessions::LOOK_EVERY;
use domain_store::Attached;
use std::path::Path;

pub(super) fn start(data_root: &Path, wake: armillary::Wake) -> Option<Keeper> {
    if std::env::var_os("TURNSTONE_ROOT").is_some() {
        return None;
    }
    let open = || {
        let endpoint = ostiary::app_admission::configured_app_endpoint();
        let declaration = crate::identity::app_declaration();
        let used = community_list::used(crate::identity::CUSTODY_APP, declaration);
        let open = Attached::open(&used, endpoint, None, None)?;
        let persona = open.persona().to_owned();
        Ok((open, persona))
    };
    let sessions = crate::session::sessions_root(data_root);
    let here = move || open_here(&sessions);
    Keeper::start(data_root, open, here, LOOK_EVERY, wake)
        .inspect_err(|reason| tracing::warn!(%reason, "the list of communities is not kept"))
        .ok()
}

impl Shell {
    pub(super) fn pump_communities(&mut self) {
        let news = std::mem::take(&mut self.app.community_news);
        let Some(keeper) = &self.communities else {
            return;
        };
        let mut joined = None;
        for (event, moot) in news {
            if event == Event::Joined {
                joined = Some(moot);
            } else if let Some(root) = self.app.personae_root() {
                let told = told(event, &root, moot, now_ms());
                keeper.notes.command(told);
                self.last_note = None;
            }
        }
        let binding = self.app.place.binding().map(|binding| binding.moot);
        joined.take_if(|moot| binding != Some(*moot));
        if let PlaceState::Offline {
            binding, snapshot, ..
        } = &self.app.place
        {
            let note = opened(binding, snapshot, joined.is_some(), now_ms());
            let said = |last: &Note| last.found == note.found && last.moot == note.moot;
            if joined.take().is_some() || !self.last_note.as_ref().is_some_and(said) {
                keeper.notes.command(note.clone());
                self.last_note = Some(note);
            }
        }
        let opening = joined.map(|moot| (Event::Joined, moot));
        self.app.community_news.extend(opening);
        let reports: Vec<_> = keeper.reports.try_iter().collect();
        for report in reports {
            match report {
                Report::Listed(all) => {
                    self.app.communities = all;
                    self.run_effects(vec![crate::action::Effect::Redraw]);
                },
                Report::Waiting(reason) => {
                    tracing::info!(%reason, "the list of communities waits for Djinn");
                },
            }
        }
    }
}
