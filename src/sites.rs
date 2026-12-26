use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use inker::{PermissionDescriptor, PermissionState};
use jiff::tz::TimeZone;
use netfetcher::{CookieId, CookieRecord, SameSite};
use url::Url;

use crate::app::page_zoom_percent;
use crate::content::engine_label;
use crate::page_storage::{Stored, size};
use crate::session::site_settings::{NewWindows, SiteSettings};
use crate::session::web_facets::web_origin;

const ASKED_FOR: [PermissionDescriptor; 5] = [
    PermissionDescriptor::Camera,
    PermissionDescriptor::Microphone,
    PermissionDescriptor::Geolocation,
    PermissionDescriptor::Notifications,
    PermissionDescriptor::ClipboardRead,
];
const LONGEST: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    pub shown: Option<String>,
    pub on_map: bool,
    pub settings: BTreeMap<String, SiteSettings>,
    pub permissions: Vec<(String, PermissionDescriptor, PermissionState)>,
    pub engines: Vec<(String, String)>,
    pub hosted: Vec<(String, Answer)>,
    pub cookies: u64,
    pub stored: Arc<Vec<Stored>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Answer {
    Closed,
    Asked,
    Refused(String),
    Cookies(Vec<Cookie>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cookie {
    pub engine: Option<String>,
    pub id: CookieId,
    pub about: String,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Listing {
    pub sites: Vec<(String, String)>,
    pub record: Option<Record>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Record {
    pub origin: String,
    pub domain: String,
    pub on_map: bool,
    pub settings: SiteSettings,
    pub engines: Vec<(String, String)>,
    pub permissions: Vec<(PermissionDescriptor, PermissionState)>,
    pub cookies: Vec<Cookie>,
    pub elsewhere: Vec<String>,
    pub stored: Vec<String>,
}

impl Kept {
    pub fn list(&self, jar: Vec<CookieRecord>, zone: &TimeZone) -> Listing {
        let mut cookies: BTreeMap<String, Vec<CookieRecord>> = BTreeMap::new();
        for cookie in jar {
            let domain = domain_of(&format!("https://{}", cookie.domain));
            cookies.entry(domain).or_default().push(cookie);
        }
        let Some(origin) = &self.shown else {
            let sites = self.rows(&cookies);
            return Listing {
                sites,
                record: None,
            };
        };
        let domain = domain_of(origin);
        let own = cookies.remove(&domain).unwrap_or_default();
        Listing {
            sites: Vec::new(),
            record: Some(self.record(origin, domain, own, zone)),
        }
    }

    fn rows(&self, cookies: &BTreeMap<String, Vec<CookieRecord>>) -> Vec<(String, String)> {
        let answered = self.permissions.iter().map(|(origin, _, _)| origin);
        let mut stored = BTreeMap::<_, u64>::new();
        for held in self.stored.iter() {
            if let Some(origin) = web_origin(&held.origin) {
                *stored.entry(origin).or_default() += held.bytes();
            }
        }
        let held = self.settings.keys().chain(answered).chain(stored.keys());
        let mut origins: BTreeSet<String> = held.cloned().collect();
        let named: BTreeSet<String> = origins.iter().map(|origin| domain_of(origin)).collect();
        let others = cookies.keys().filter(|domain| !named.contains(*domain));
        origins.extend(others.map(|domain| format!("https://{domain}")));
        let mut rows: Vec<_> = origins
            .into_iter()
            .map(|origin| {
                let mut facts = Vec::new();
                if let Some(site) = self.settings.get(&origin) {
                    facts.extend(site.viewer.as_deref().map(engine_label));
                    facts.extend(site.zoom.map(percent));
                    facts.extend(match site.new_windows {
                        NewWindows::Ask => None,
                        NewWindows::Open => Some("opens new windows".to_owned()),
                        NewWindows::Block => Some("blocks new windows".to_owned()),
                    });
                    facts.extend(site.unfiltered.then(|| "no filter lists".to_owned()));
                }
                let answers = self
                    .permissions
                    .iter()
                    .filter(|(held, _, _)| *held == origin);
                facts.extend(counted(answers.count(), "permission"));
                let held = cookies.get(&domain_of(&origin)).map_or(0, Vec::len);
                facts.extend(counted(held, "cookie"));
                let stored = stored.get(&origin);
                facts.extend(stored.map(|&bytes| format!("{} stored", size(bytes))));
                (origin, facts.join(" · "))
            })
            .collect();
        rows.sort_by(|(one, _), (other, _)| host(one).cmp(host(other)));
        rows
    }

    fn record(
        &self,
        origin: &str,
        domain: String,
        jar: Vec<CookieRecord>,
        zone: &TimeZone,
    ) -> Record {
        let mut permissions = ASKED_FOR
            .map(|asked| (asked, PermissionState::Prompt))
            .to_vec();
        for (_, permission, state) in self
            .permissions
            .iter()
            .filter(|(held, _, _)| held == origin)
        {
            match permissions
                .iter_mut()
                .find(|(asked, _)| asked == permission)
            {
                Some(row) => row.1 = *state,
                None => permissions.push((permission.clone(), *state)),
            }
        }
        let mut cookies: Vec<Cookie> = jar
            .iter()
            .map(|cookie| Cookie {
                engine: None,
                id: cookie.id(),
                about: about(cookie, zone),
            })
            .collect();
        cookies.sort_by(|one, other| one.about.cmp(&other.about));
        let mut elsewhere = Vec::new();
        for (engine, answer) in &self.hosted {
            let engine = engine_label(engine);
            elsewhere.push(match answer {
                Answer::Closed => format!(
                    "{engine} keeps its own cookies. To see or clear them, open a page in it first."
                ),
                Answer::Asked => format!("Asking {engine} for its cookies."),
                Answer::Refused(why) => {
                    format!("{engine} keeps its own cookies and can't list them here: {why}.")
                },
                Answer::Cookies(held) if held.is_empty() => {
                    format!("{engine} has no cookies for this address.")
                },
                Answer::Cookies(held) => {
                    cookies.extend(held.iter().cloned());
                    continue;
                },
            });
        }
        let stored = self.stored.iter().filter(|held| held.belongs_to(&domain));
        Record {
            origin: origin.to_owned(),
            stored: stored.map(ToString::to_string).collect(),
            domain,
            on_map: self.on_map,
            settings: self.settings.get(origin).cloned().unwrap_or_default(),
            engines: self.engines.clone(),
            permissions,
            cookies,
            elsewhere,
        }
    }
}

impl Record {
    pub fn shares_cookies(&self) -> bool {
        host(&self.origin).split(':').next() != Some(self.domain.as_str())
    }
}

pub(crate) fn percent(zoom: f32) -> String {
    format!("{}%", page_zoom_percent(Some(zoom)))
}

pub(crate) fn domain_of(origin: &str) -> String {
    let url = Url::parse(origin).ok();
    url.and_then(|url| netfetcher::registrable_domain(&url))
        .unwrap_or_else(|| host(origin).to_owned())
}

pub(crate) fn typed_origin(typed: &str) -> Option<String> {
    if typed.contains("://") {
        return web_origin(typed);
    }
    let named = typed.contains('.') || typed.starts_with("localhost");
    (named && !typed.contains(char::is_whitespace))
        .then(|| web_origin(&format!("https://{typed}")))?
}

pub(crate) fn about(cookie: &CookieRecord, zone: &TimeZone) -> String {
    let mut facts = vec![shortened(&cookie.name)];
    facts.push(match cookie.host_only {
        true => cookie.domain.clone(),
        false => format!("all of {}", cookie.domain),
    });
    if cookie.path != "/" {
        facts.push(format!("under {}", shortened(&cookie.path)));
    }
    let end = cookie
        .expires
        .and_then(|at| jiff::Timestamp::from_second(at as i64).ok());
    facts.push(match end {
        Some(at) => {
            let day = at.to_zoned_datetime(zone.clone());
            format!("until {}", day.strftime("%-d %B %Y"))
        },
        None => "no end date".to_owned(),
    });
    let marks = [
        (cookie.secure, "Secure"),
        (cookie.http_only, "HttpOnly"),
        (
            cookie.same_site == Some(SameSite::Strict),
            "SameSite=Strict",
        ),
        (cookie.same_site == Some(SameSite::None), "SameSite=None"),
    ];
    let marks = marks.into_iter().filter(|(set, _)| *set);
    facts.extend(marks.map(|(_, mark)| mark.to_owned()));
    facts.join(" · ")
}

fn host(origin: &str) -> &str {
    origin.split_once("://").map_or(origin, |(_, host)| host)
}

fn counted(count: usize, noun: &str) -> Option<String> {
    let plural = if count == 1 { "" } else { "s" };
    (count > 0).then(|| format!("{count} {noun}{plural}"))
}

pub(crate) fn shortened(text: &str) -> String {
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
#[path = "sites/tests.rs"]
mod tests;
