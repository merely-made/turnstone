use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use fetch::{FilterLists, ListFilter, ListState, Purpose, Stores, Updates, WantedList};
use jiff::tz::TimeZone;
use pandect::{ApplicationSettings, FilterListChoice};
use serde::Deserialize;

pub(crate) const SECTION: &str = "filter-lists";
const CATALOGUE: &str = include_str!("../application/filter_lists.toml");

static OFFERED: LazyLock<Catalogue> = LazyLock::new(|| {
    toml::from_str(CATALOGUE).expect("application/filter_lists.toml lists filter lists")
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    badware: Group,
    content: Group,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    on: bool,
    list: Vec<Offer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    name: String,
    about: String,
    address: String,
    #[serde(default)]
    usual: bool,
}

impl Catalogue {
    fn group(&self, purpose: Purpose) -> &Group {
        match purpose {
            Purpose::Badware => &self.badware,
            Purpose::Content => &self.content,
        }
    }

    fn offers(&self) -> impl Iterator<Item = (Purpose, &Offer)> {
        [Purpose::Badware, Purpose::Content]
            .into_iter()
            .flat_map(|purpose| {
                let offers = self.group(purpose).list.iter();
                offers.map(move |offer| (purpose, offer))
            })
    }

    fn starts_on(&self, purpose: Purpose, offer: &Offer) -> bool {
        let scripted = std::env::var_os("TURNSTONE_SCENARIO").is_some();
        self.group(purpose).on && offer.usual && !scripted
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub address: String,
    pub name: String,
    pub about: String,
    pub purpose: Purpose,
    pub usual: bool,
    pub added: bool,
    pub on: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    pub lists: Vec<Choice>,
    pub update: bool,
}

impl Choices {
    pub fn of(settings: &ApplicationSettings) -> Self {
        let chosen = &settings.filter_lists;
        let offered = OFFERED.offers().map(|(purpose, offer)| {
            let start = OFFERED.starts_on(purpose, offer);
            Choice {
                address: offer.address.clone(),
                name: offer.name.clone(),
                about: offer.about.clone(),
                purpose,
                usual: offer.usual,
                added: false,
                on: chosen.get(&offer.address).map_or(start, |choice| choice.on),
            }
        });
        let added = chosen
            .iter()
            .filter(|(address, _)| offer(address).is_none())
            .map(|(address, choice)| Choice {
                address: address.clone(),
                name: short(address).to_owned(),
                about: String::new(),
                purpose: purpose(choice.badware),
                usual: false,
                added: true,
                on: choice.on,
            });
        Self {
            lists: offered.chain(added).collect(),
            update: settings.filter_lists_update,
        }
    }

    pub fn kind(&self, purpose: Purpose) -> Option<bool> {
        let lists = || self.lists.iter().filter(|list| list.purpose == purpose);
        if !lists().any(|list| list.on) {
            return Some(false);
        }
        let mut usual = lists().filter(|list| list.usual);
        usual.all(|list| list.on).then_some(true)
    }

    pub fn any_on(&self) -> bool {
        self.lists.iter().any(|list| list.on)
    }

    fn wanted(&self) -> Vec<WantedList> {
        let on = self.lists.iter().filter(|list| list.on);
        on.map(|list| WantedList {
            address: list.address.clone(),
            name: list.name.clone(),
            purpose: list.purpose,
        })
        .collect()
    }

    fn updates(&self) -> Updates {
        match self.update {
            _ if crate::offline::enabled() => Updates::Never,
            true => Updates::WhenDue,
            false => Updates::OnlyNew,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Use { address: String, on: bool },
    UseKind { purpose: Purpose, on: bool },
    Add { address: String, purpose: Purpose },
    Remove(String),
    Update(bool),
    CheckNow,
}

impl Command {
    pub fn change(&self, settings: &mut ApplicationSettings) -> Result<(), String> {
        match self {
            Self::Use { address, on } => switch(settings, address, *on)?,
            Self::UseKind { purpose, on } => {
                let lists = Choices::of(settings).lists.into_iter();
                for list in lists.filter(|list| list.purpose == *purpose) {
                    if !on || list.usual || list.added {
                        switch(settings, &list.address, *on)?;
                    }
                }
            },
            Self::Add { address, purpose } => {
                let address = typed_address(address)
                    .ok_or_else(|| format!("{address} is not the address of a list"))?;
                if offer(&address).is_some() {
                    return switch(settings, &address, true);
                }
                let badware = *purpose == Purpose::Badware;
                let choice = FilterListChoice { on: true, badware };
                settings.filter_lists.insert(address, choice);
            },
            Self::Remove(address) => drop(settings.filter_lists.remove(address)),
            Self::Update(on) => settings.filter_lists_update = *on,
            Self::Show | Self::CheckNow => {},
        }
        Ok(())
    }
}

fn switch(settings: &mut ApplicationSettings, address: &str, on: bool) -> Result<(), String> {
    let held = &mut settings.filter_lists;
    if let Some((purpose, offer)) = offer(address) {
        if OFFERED.starts_on(purpose, offer) == on {
            held.remove(address);
        } else {
            let badware = purpose == Purpose::Badware;
            held.insert(address.to_owned(), FilterListChoice { on, badware });
        }
        return Ok(());
    }
    let list = held.get_mut(address);
    list.ok_or_else(|| format!("no filter list is held for {address}"))?
        .on = on;
    Ok(())
}

fn offer(address: &str) -> Option<(Purpose, &'static Offer)> {
    OFFERED.offers().find(|(_, offer)| offer.address == address)
}

fn purpose(badware: bool) -> Purpose {
    match badware {
        true => Purpose::Badware,
        false => Purpose::Content,
    }
}

pub fn typed_address(typed: &str) -> Option<String> {
    let url = url::Url::parse(typed.trim()).ok()?;
    let web = matches!(url.scheme(), "http" | "https") && url.path() != "/";
    web.then(|| url.to_string())
}

fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

fn short(address: &str) -> &str {
    address.split_once("://").map_or(address, |(_, rest)| rest)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub choices: Arc<Choices>,
    pub states: Vec<ListState>,
    pub checking: bool,
}

impl Listing {
    pub fn name(&self, list: &Choice) -> String {
        let title = self.state(list).and_then(|state| state.facts.title.clone());
        title.filter(|_| list.added).map_or_else(
            || list.name.clone(),
            |title| crate::sites::shortened(&title),
        )
    }

    pub fn summary(&self, purpose: Purpose) -> String {
        let lists = self.choices.lists.iter();
        let on: Vec<_> = lists
            .filter(|list| list.on && list.purpose == purpose)
            .collect();
        let held = on.iter().filter_map(|list| self.state(list));
        let rules = held.map(|state| state.facts.rules).sum();
        match on.len() {
            0 => "No list is on".to_owned(),
            lists => format!("{}, {}", counted(lists, "list"), counted(rules, "rule")),
        }
    }

    pub fn facts(&self, list: &Choice, zone: &TimeZone) -> String {
        let mut facts = Vec::new();
        facts.extend((!list.about.is_empty()).then(|| list.about.clone()));
        if list.added {
            facts.push(list.address.clone());
        }
        if let Some(state) = self.state(list).filter(|_| list.on) {
            let read = state.facts.rules;
            let date = state
                .checked
                .and_then(|at| jiff::Timestamp::try_from(at).ok());
            facts.extend((state.bytes > 0).then(|| counted(read, "rule")));
            facts.extend(date.map(|at| {
                let at = at.to_zoned_datetime(zone.clone());
                format!("checked {}", at.strftime("%-d %B %Y at %H:%M"))
            }));
            match &state.failed {
                Some(why) => facts.push(format!("could not be read: {why}")),
                None if state.bytes == 0 => facts.push("not read yet".to_owned()),
                None => {},
            }
        }
        facts.join(" \u{b7} ")
    }

    fn state(&self, list: &Choice) -> Option<&ListState> {
        let mut states = self.states.iter();
        states.find(|state| state.address == list.address)
    }
}

pub struct Lists {
    kept: FilterLists,
    choices: Arc<Choices>,
    changed: Arc<AtomicBool>,
    wake: armillary::Wake,
}

impl Lists {
    pub fn open(
        folder: &Path,
        stores: &Stores,
        choices: Arc<Choices>,
        wake: armillary::Wake,
    ) -> io::Result<Self> {
        let changed = Arc::new(AtomicBool::new(true));
        let (told, woken) = (changed.clone(), wake.clone());
        let kept = FilterLists::open(folder, stores, move || {
            told.store(true, Ordering::Release);
            woken();
        })?;
        kept.want(choices.wanted(), choices.updates());
        Ok(Self {
            kept,
            choices,
            changed,
            wake,
        })
    }

    pub fn filter(&self) -> &Arc<ListFilter> {
        self.kept.filter()
    }

    pub fn follow(&mut self, choices: &Arc<Choices>) {
        if self.choices != *choices {
            self.choices = choices.clone();
            self.kept.want(choices.wanted(), choices.updates());
            self.changed.store(true, Ordering::Release);
            (self.wake)();
        }
    }

    pub fn check_now(&self) {
        self.kept.check_now();
    }

    pub fn news(&self) -> Option<Listing> {
        let changed = self.changed.swap(false, Ordering::AcqRel);
        changed.then(|| Listing {
            choices: self.choices.clone(),
            states: self.kept.states(),
            checking: self.kept.is_checking(),
        })
    }
}

#[cfg(test)]
#[path = "filter_lists/tests.rs"]
mod tests;
