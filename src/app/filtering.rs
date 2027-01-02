use std::sync::Arc;

use fetch::{Blocked, ListFilter};
use netfetcher::Destination;
use url::Url;
use uuid::Uuid;

use super::*;
use crate::action::ContentControl;
use crate::content::{ContentLane, NodeContent, Refusal};

pub(crate) const FACT: &str = "Filter lists";
const SHOWN: usize = 40;

impl App {
    pub(crate) fn follow_filter(&mut self, filter: Arc<ListFilter>) {
        self.filter = filter;
        self.spare_sites();
    }

    pub(super) fn spare_sites(&self) {
        let sites = self.browser.sites.iter();
        let spared = sites.filter(|(_, site)| site.unfiltered);
        let origins = spared.filter_map(|(origin, _)| Some(Url::parse(origin).ok()?.origin()));
        self.filter.leave_unfiltered(origins);
    }

    pub(super) fn unfiltered_site(&self, address: &str) -> bool {
        let site = self.browser.site_of(address);
        site.is_some_and(|site| site.unfiltered)
    }

    fn follows_lists(&self, member: Uuid) -> bool {
        self.content.facts(member).is_none_or(|facts| {
            facts.lane == ContentLane::Document || facts.capabilities.request_filter.is_available()
        })
    }

    pub(crate) fn site_filtering(&self, member: Uuid, address: &str) -> Option<bool> {
        let filtered = self.filter_lists.any_on() && self.follows_lists(member);
        filtered.then(|| !self.unfiltered_site(address))
    }

    pub(super) fn load_with_other_lists(&mut self, session: Uuid, address: String) -> Vec<Effect> {
        if self.node_uses_web_surface(session) {
            if !self.follows_lists(session) {
                return Vec::new();
            }
            self.content.take_surface_traversal(session);
            return self.send_live_control(session, ContentControl::Reload);
        }
        if self.content.live_views.contains_key(&session) {
            return Vec::new();
        }
        self.content.forget_fetched(session);
        self.respawn_content(session, address)
    }

    pub(crate) fn connection_report(&self, member: Uuid, address: &str) -> Vec<(String, String)> {
        let mut rows = self.content.connection_report(member, address);
        if let Some(page) = self.loaded_page(member, address) {
            rows.push((FACT.to_owned(), self.filtering_fact(member, address, &page)));
        }
        if self.network.is_offline() {
            rows.push(("Network".to_owned(), "Offline mode is on".to_owned()));
        }
        rows
    }

    fn filtering_fact(&self, member: Uuid, address: &str, page: &Url) -> String {
        if matches!(self.content.get(member), Some(NodeContent::Refused(_))) {
            return "Stopped this page".to_owned();
        }
        match self.site_filtering(member, address) {
            None if self.filter_lists.any_on() => {
                "Not used by this viewer, except to stop dangerous pages".to_owned()
            },
            None => "None turned on".to_owned(),
            Some(false) => "Off for this site, except for dangerous addresses".to_owned(),
            Some(true) => match self.filter.counts(page) {
                (_, 0) => "On, nothing blocked".to_owned(),
                (asked, stopped) => format!("{stopped} of {asked} requests blocked"),
            },
        }
    }

    pub(crate) fn blocked_requests(&self, member: Uuid, address: &str) -> Vec<(String, String)> {
        let page = self.loaded_page(member, address);
        let page = page.filter(|page| self.filter.counts(page).1 > 0);
        let blocked = page.map_or_else(Vec::new, |page| self.filter.report(&page).blocked);
        let mut rows: Vec<_> = blocked.iter().take(SHOWN).map(blocked_row).collect();
        if let Some(more) = blocked.len().checked_sub(SHOWN).filter(|more| *more > 0) {
            rows.push(("More".to_owned(), format!("{more} other addresses")));
        }
        rows
    }

    fn loaded_page(&self, member: Uuid, address: &str) -> Option<Url> {
        let held = self.content.fetched_for_spawn(member, address);
        let shown = held.and_then(|document| document.effective_url.as_deref());
        let page = Url::parse(shown.unwrap_or(address)).ok()?;
        matches!(page.scheme(), "http" | "https").then_some(page)
    }

    pub(super) fn page_refused(
        &mut self,
        request: fetch::FetchRequestId,
        node: Uuid,
        url: &str,
        refused: String,
    ) -> Vec<Effect> {
        match self.content.settle_fetch(node, request) && self.is_page_of(node, url) {
            true => self.refuse(node, refused, false),
            false => Vec::new(),
        }
    }

    pub(crate) fn refuse_listed(&mut self, node: Uuid, address: &str) -> Vec<Effect> {
        match self.listed(address) {
            true => self.refuse(node, address.to_owned(), false),
            false => Vec::new(),
        }
    }

    pub(crate) fn refuse_followed(&mut self, node: Uuid, address: &str) -> Vec<Effect> {
        let own = self.content_address(node);
        let link_followed = own.is_some_and(|own| !same_page(own, address));
        match self.listed(address) {
            true => self.refuse(node, address.to_owned(), link_followed),
            false => Vec::new(),
        }
    }

    fn listed(&self, address: &str) -> bool {
        Url::parse(address).is_ok_and(|url| self.filter.warning(&url).is_some())
    }

    pub(crate) fn refuse_listed_pages(&mut self) -> Vec<Effect> {
        let states = self.content.states();
        let open = states.filter(|(_, state)| matches!(state, NodeContent::Live));
        let open: Vec<_> = open
            .filter_map(|(node, _)| Some((node, self.content_address(node)?.to_owned())))
            .collect();
        open.into_iter()
            .flat_map(|(node, address)| self.refuse_listed(node, &address))
            .collect()
    }

    fn refuse(&mut self, node: Uuid, address: String, link_followed: bool) -> Vec<Effect> {
        let hit = Url::parse(&address).ok();
        let hit = hit.and_then(|url| self.filter.warning(&url));
        let (rule, list) = hit.map_or_else(Default::default, |hit| (hit.rule, hit.list));
        let mut effects = self.open_tile_beside_map(node);
        self.content.note_refused(
            node,
            Refusal {
                address,
                rule,
                list,
                link_followed,
            },
        );
        self.events.push(AppEvent::ContentState {
            node,
            state: "refused".to_owned(),
        });
        effects.extend([Effect::CloseContent { node }, Effect::Redraw]);
        effects
    }

    pub(super) fn open_refused(&mut self, node: Uuid) -> Vec<Effect> {
        let Some(NodeContent::Refused(refusal)) = self.content.get(node) else {
            return Vec::new();
        };
        let Ok(refused) = Url::parse(&refusal.address) else {
            return Vec::new();
        };
        let (address, link_followed) = (refusal.address.clone(), refusal.link_followed);
        self.filter.open_anyway(&refused);
        if link_followed && !self.reading.pages.contains(node) {
            return self.open_address_in_tile(node, address);
        }
        let mut effects = match link_followed {
            true => self.commit_live_page(node, address),
            false => Vec::new(),
        };
        effects.extend(self.open_again(node));
        effects
    }
}

fn same_page(one: &str, other: &str) -> bool {
    let read = |address| Url::parse(address).ok();
    read(one) == read(other)
}

fn blocked_row(blocked: &Blocked) -> (String, String) {
    let times = match blocked.times {
        0 | 1 => String::new(),
        times => format!(" ({times} times)"),
    };
    let rule = &blocked.hit.rule;
    let by = match &blocked.hit.list {
        Some(list) => format!("{list}: {rule}"),
        None => rule.clone(),
    };
    (
        kind(blocked.destination).to_owned(),
        format!("{}{times}, by {by}", blocked.url),
    )
}

fn kind(destination: Destination) -> &'static str {
    match destination {
        Destination::Document => "Page",
        Destination::Iframe => "Frame",
        Destination::Image => "Image",
        Destination::Script => "Script",
        Destination::Worker => "Worker",
        Destination::Report => "Report",
        Destination::Style => "Style sheet",
        Destination::Font => "Font",
        Destination::Audio | Destination::Video => "Sound or video",
        Destination::Empty | Destination::Json => "Data",
        Destination::Text => "Other",
    }
}

#[cfg(test)]
#[path = "filtering/tests.rs"]
mod tests;
