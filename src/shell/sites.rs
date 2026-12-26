use std::collections::{BTreeMap, BTreeSet};

use inker::{SurfaceError, WebRequestId};
use jiff::tz::TimeZone;
use netfetcher::{CookieId, CookieRecord, SameSite};
use uuid::Uuid;

use super::*;
use crate::app::sites::ProfileEdit;
use crate::content::{ContentStates, EngineFamily};
use crate::observe::AppEvent;
use crate::panes::{PaneKindId, kind};
use crate::sites::{Answer, Cookie, Kept};

#[derive(Default)]
pub(super) struct HostedCookies {
    last: u64,
    asked: BTreeMap<u64, Question>,
    answers: BTreeMap<String, Result<Vec<inker::Cookie>, String>>,
}

struct Question {
    engine: String,
    forget: bool,
}

impl HostedCookies {
    fn start_over(&mut self) {
        self.answers.clear();
        self.asked.retain(|_, question| question.forget);
    }

    fn waits_for(&self, engine: &str) -> bool {
        let mut asked = self.asked.values();
        asked.any(|question| question.engine == engine && !question.forget)
    }

    fn ask(
        &mut self,
        pages: &mut impl NodeSurfaces,
        content: &ContentStates,
        origin: &str,
        forget: bool,
    ) {
        let mut done = BTreeSet::new();
        for (session, producer) in pages.surfaces_mut() {
            let Some(engine) = content.facts(session).map(|facts| facts.engine.clone()) else {
                continue;
            };
            let known = self.answers.contains_key(&engine) || self.waits_for(&engine);
            if done.contains(&engine) || (known && !forget) {
                continue;
            }
            let Some(web) = producer.as_web_surface() else {
                continue;
            };
            let id = self.last + 1;
            match web.request_cookies_for_url(WebRequestId::new(id), &format!("{origin}/")) {
                Ok(()) => {
                    self.last = id;
                    let engine = engine.clone();
                    self.asked.insert(id, Question { engine, forget });
                },
                Err(error) if !forget => {
                    self.answers.insert(engine.clone(), Err(error.to_string()));
                },
                Err(_) => {},
            }
            done.insert(engine);
        }
    }

    fn arrived(
        &mut self,
        pages: &mut impl NodeSurfaces,
        page: Uuid,
        id: WebRequestId,
        result: Result<Vec<inker::Cookie>, SurfaceError>,
    ) {
        let Some(Question { engine, forget }) = self.asked.remove(&id.get()) else {
            return;
        };
        let held = result.map_err(|error| error.to_string());
        if !forget {
            self.answers.insert(engine, held);
            return;
        }
        self.answers.remove(&engine);
        let web = pages
            .surface_mut(&page)
            .and_then(|page| page.as_web_surface());
        if let (Some(web), Ok(cookies)) = (web, held) {
            let kept = cookies
                .iter()
                .filter(|cookie| web.delete_cookie(cookie).is_err());
            let kept = kept.count();
            tracing::debug!(
                asked = cookies.len(),
                kept,
                "a hosted engine's cookies went"
            );
        }
    }

    fn remove(
        &mut self,
        pages: &mut impl NodeSurfaces,
        content: &ContentStates,
        engine: &str,
        cookie: &CookieId,
    ) -> Result<(), SurfaceError> {
        let Some(Ok(held)) = self.answers.remove(engine) else {
            return Ok(());
        };
        let Some(cookie) = held.iter().find(|held| id_of(held) == *cookie) else {
            return Ok(());
        };
        for (session, producer) in pages.surfaces_mut() {
            let facts = content.facts(session);
            if facts.is_some_and(|facts| facts.engine == engine)
                && let Some(web) = producer.as_web_surface()
            {
                return web.delete_cookie(cookie);
            }
        }
        Ok(())
    }

    fn answer(&self, engine: &str) -> Answer {
        match self.answers.get(engine) {
            Some(Ok(held)) => Answer::Cookies(
                held.iter()
                    .map(|cookie| Cookie {
                        engine: Some(engine.to_owned()),
                        id: id_of(cookie),
                        about: format!(
                            "{} · {}",
                            crate::sites::about(&record_of(cookie), &TimeZone::system()),
                            crate::content::engine_label(engine)
                        ),
                    })
                    .collect(),
            ),
            Some(Err(why)) => Answer::Refused(why.clone()),
            None if self.waits_for(engine) => Answer::Asked,
            None => Answer::Closed,
        }
    }
}

fn record_of(cookie: &inker::Cookie) -> CookieRecord {
    CookieRecord {
        name: cookie.name.clone(),
        value: String::new(),
        domain: cookie.domain.trim_start_matches('.').to_owned(),
        host_only: !cookie.domain.starts_with('.'),
        path: cookie.path.clone(),
        secure: cookie.secure,
        http_only: cookie.http_only,
        same_site: cookie.same_site.map(|same_site| match same_site {
            inker::SameSite::Strict => SameSite::Strict,
            inker::SameSite::Lax => SameSite::Lax,
            inker::SameSite::None => SameSite::None,
        }),
        expires: cookie.expires,
    }
}

fn id_of(cookie: &inker::Cookie) -> CookieId {
    record_of(cookie).id()
}

impl Shell {
    pub(super) fn edit_profile(&mut self, edit: ProfileEdit) {
        let (what, origin, saved) = match edit {
            ProfileEdit::Permission {
                origin,
                permission,
                state,
            } => {
                let saved = self.web_policy.set_permission(&origin, &permission, state);
                (
                    "permission",
                    origin,
                    saved.map_err(|error| error.to_string()),
                )
            },
            ProfileEdit::RemoveCookie {
                origin,
                engine,
                cookie,
            } => {
                let removed = match engine {
                    Some(engine) => {
                        let pages = &mut self.content_sessions;
                        let content = &self.app.content;
                        self.hosted_cookies.remove(pages, content, &engine, &cookie)
                    },
                    None => {
                        fetch::remove_cookie(&cookie);
                        self.cookie_custody.flush();
                        Ok(())
                    },
                };
                (
                    "cookie-removed",
                    origin,
                    removed.map_err(|error| error.to_string()),
                )
            },
            ProfileEdit::ForgetSite(origin) => {
                let domain = crate::sites::domain_of(&origin);
                self.site_data.forget_site(&domain);
                self.cookie_custody.flush();
                self.hosted_cookies.ask(
                    &mut self.content_sessions,
                    &self.app.content,
                    &origin,
                    true,
                );
                let saved = self.web_policy.forget_site(&origin);
                (
                    "forgotten",
                    origin,
                    saved.map_err(|error| error.to_string()),
                )
            },
        };
        if let Err(error) = saved {
            tracing::warn!(%error, what, "a site's record was not changed");
            let notice = format!("Could not change what is kept for {origin}: {error}");
            self.live_settings.report_status(Some(notice));
        }
        self.app.note(AppEvent::SiteEdited { what, origin });
        self.publish_pack_listings();
    }

    pub(super) fn publish_sites(&mut self) -> bool {
        let settings = PaneKindId::new(kind::SETTINGS);
        if self.app.panes_of_kind(&settings).is_empty() {
            self.sites = None;
            return false;
        }
        let shown = self.app.shown_site().map(str::to_owned);
        if self.sites.as_ref().map(|kept| &kept.shown) != Some(&shown) {
            self.hosted_cookies.start_over();
        }
        if let Some(origin) = &shown {
            self.hosted_cookies
                .ask(&mut self.content_sessions, &self.app.content, origin, false);
        }
        let engines = || self.app.site_engines();
        let hosted = engines().filter(|engine| engine.family == EngineFamily::Surface);
        let answers = self.web_policy.registry().all();
        let kept = Kept {
            on_map: shown
                .as_deref()
                .is_some_and(|origin| self.app.site_on_map(origin)),
            settings: self.app.browser.sites.clone(),
            permissions: answers
                .map(|(origin, permission, state)| (origin.to_owned(), permission.clone(), state))
                .collect(),
            engines: engines()
                .map(|engine| (engine.id.clone(), engine.label.clone()))
                .collect(),
            hosted: hosted
                .map(|engine| (engine.id.clone(), self.hosted_cookies.answer(&engine.id)))
                .collect(),
            cookies: fetch::cookie_changes(),
            stored: self.site_data.stored().clone(),
            shown,
        };
        if self.sites.as_ref() == Some(&kept) {
            return false;
        }
        let listing = kept.list(fetch::session_jar().all_records(), &TimeZone::system());
        self.sites = Some(kept);
        self.live_settings.publish_sites(listing);
        true
    }

    pub(super) fn hosted_cookies_arrived(
        &mut self,
        page: Uuid,
        id: WebRequestId,
        result: Result<Vec<inker::Cookie>, SurfaceError>,
    ) {
        self.hosted_cookies
            .arrived(&mut self.content_sessions, page, id, result);
        self.request_redraw();
    }
}

#[cfg(test)]
#[path = "sites/tests.rs"]
mod tests;
