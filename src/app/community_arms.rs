use super::App;
use crate::action::{Action, Effect};
use crate::communities::{Event, line};
use crate::place::PlaceId;

impl App {
    pub(crate) fn place_lines(&self) -> Vec<String> {
        let mut lines = self.place.status_lines();
        if !self.communities.is_empty() {
            lines.push("Your communities, on all your devices:".into());
            lines.extend(self.communities.iter().map(line));
        }
        lines
    }

    pub(super) fn community_actions(&self) -> Vec<(String, Action)> {
        let gone = self.communities.iter().filter(|one| one.may_be_forgotten());
        gone.map(|one| {
            let moot = PlaceId(one.belonging.moot.0);
            (
                format!("Take {} off your communities", one.name()),
                Action::ForgetCommunity(moot),
            )
        })
        .collect()
    }

    pub(super) fn forget_community(&mut self, moot: PlaceId) -> Vec<Effect> {
        self.community_news.push((Event::Forgotten, moot));
        self.communities
            .retain(|one| one.belonging.moot.0 != moot.0);
        vec![Effect::Redraw]
    }
}
