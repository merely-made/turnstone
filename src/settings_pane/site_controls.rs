use inker::PermissionState;

use super::site_data_controls::note;
use super::*;
use crate::action::Action;
use crate::app::sites::{Command, ProfileEdit, SECTION};
use crate::app::{PAGE_ZOOM_DEFAULT, next_page_zoom};
use crate::session::site_settings::NewWindows;
use crate::sites::{Cookie, Listing, Record, percent, typed_origin};
use crate::user_agent_decision::permission_label;

const SITES_SHOWN: usize = 12;
const COOKIES_SHOWN: usize = 8;

pub(super) fn view(state: &SettingsState) -> SettingsView {
    let listing = state.live_settings.sites();
    let rows = match &listing.record {
        Some(site) => record(site, state.first_cookie),
        None => list(&listing, state),
    };
    let title = el::<_, SettingsState, ()>("div", "Sites").attr("class", "list-section-title");
    Box::new(
        el::<_, SettingsState, ()>("section", (title, rows))
            .attr("aria-label", "Sites")
            .attr("class", "settings-section")
            .attr("data-section", SECTION),
    )
}

fn list(listing: &Listing, state: &SettingsState) -> Vec<SettingsView> {
    let typed = state.site_filter.text().trim().to_lowercase();
    let held = listing.sites.iter();
    let shown: Vec<_> = held.filter(|(origin, _)| origin.contains(&typed)).collect();
    let field = cambium::lens(
        |input: &mut cambium::TextInput| {
            cambium::text_field_typed(input).attr("aria-label", "Find a site or type its address")
        },
        |state: &mut SettingsState| &mut state.site_filter,
    );
    let mut rows = vec![
        note("What Turnstone keeps for a website, and how its pages open.".into()),
        note("Find a site or type its address".into()),
        Box::new(el::<_, SettingsState, ()>("div", field).attr("class", "pane-input")),
    ];
    let new = typed_origin(&typed).filter(|new| !shown.iter().any(|(origin, _)| origin == new));
    if let Some(origin) = &new {
        rows.push(site_row(origin, "Nothing kept yet"));
    }
    if new.is_none() || !shown.is_empty() {
        let empty = match typed.is_empty() {
            true => "Nothing is kept for any website yet",
            false => "No site here matches this",
        };
        rows.extend(cambium::shell_paged_list(
            "sites",
            empty,
            &shown,
            state.first_site,
            SITES_SHOWN,
            |(origin, facts)| site_row(origin, facts),
            |state: &mut SettingsState, start| state.first_site = start,
        ));
    }
    rows
}

fn site_row(origin: &str, facts: &str) -> SettingsView {
    let show = Command::Show(Some(origin.to_owned()));
    cambium::shell_navigation_item(
        origin,
        facts,
        Default::default(),
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            state.first_cookie = 0;
            state
                .live_settings
                .request_action(Action::Site(show.clone()));
        },
    )
}

fn record(site: &Record, first_cookie: usize) -> Vec<SettingsView> {
    let origin = || site.origin.clone();
    let title = el::<_, SettingsState, ()>("div", origin()).attr("class", "setting-label");
    let mut rows = vec![
        group(
            "",
            vec![
                press("All sites", "Show all sites", None, Some(Command::List)),
                Box::new(title),
            ],
        ),
        engines(site),
        zoom(site),
        group(
            "New windows",
            NewWindows::ALL
                .map(|policy| {
                    let label = policy.label();
                    let chosen = Some(site.settings.new_windows == policy);
                    let name = format!("New windows: {label}");
                    let origin = origin();
                    let command = Command::NewWindows { origin, policy };
                    press(label, &name, chosen, Some(command))
                })
                .into(),
        ),
    ];
    for (permission, held) in &site.permissions {
        let label = permission_label(permission);
        let answers = [
            ("Ask", PermissionState::Prompt),
            ("Allow", PermissionState::Granted),
            ("Block", PermissionState::Denied),
        ];
        let answers = answers.map(|(answer, state)| {
            let edit = ProfileEdit::Permission {
                origin: origin(),
                permission: permission.clone(),
                state,
            };
            let name = format!("{answer}: {label}");
            press(
                answer,
                &name,
                Some(state == *held),
                Some(Command::Profile(edit)),
            )
        });
        rows.push(group(&capitalized(&label), answers.into()));
    }
    let shared = match site.shares_cookies() {
        true => format!("Cookies, shared by all of {}", site.domain),
        false => "Cookies".to_owned(),
    };
    rows.push(Box::new(
        el::<_, SettingsState, ()>("div", shared).attr("class", "setting-label"),
    ));
    rows.extend(cambium::shell_paged_list(
        "cookies",
        "None in the engines built into Turnstone",
        &site.cookies,
        first_cookie,
        COOKIES_SHOWN,
        |cookie| cookie_row(&site.origin, cookie),
        |state: &mut SettingsState, start| state.first_cookie = start,
    ));
    rows.extend(site.elsewhere.iter().cloned().map(note));
    rows.push(note(
        "No engine reports yet what pages store by themselves (localStorage, IndexedDB).".into(),
    ));
    let place = match site.on_map {
        true => "Show on the map",
        false => "Put on the map",
    };
    let forget = button("Forget this site", {
        let forget = Command::Forget(origin());
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            state
                .live_settings
                .request_action(Action::Site(forget.clone()));
        }
    })
    .attr("aria-label", format!("Forget {}", site.origin))
    .attr("class", "setting-apply setting-danger")
    .attr("data-action", "forget-site");
    rows.push(group(
        "",
        vec![
            press(place, place, None, Some(Command::PutOnMap(origin()))),
            Box::new(forget),
        ],
    ));
    rows.push(note(format!(
        "Forgetting it clears all of the above and the page copies kept for {}, and signs you out there. \
        Its pages stay on the map. Other maps keep their own engine, zoom and new windows for it.",
        site.domain
    )));
    rows
}

fn engines(site: &Record) -> SettingsView {
    let chosen = site.settings.viewer.as_ref();
    let choice = |label: &str, viewer: Option<&String>| {
        let name = format!("Open with: {label}");
        let origin = site.origin.clone();
        let pressed = Some(chosen == viewer);
        let viewer = viewer.cloned();
        press(
            label,
            &name,
            pressed,
            Some(Command::OpenWith { origin, viewer }),
        )
    };
    let mut choices = vec![choice("Default", None)];
    choices.extend(
        site.engines
            .iter()
            .map(|(id, label)| choice(label, Some(id))),
    );
    if let Some(gone) = chosen.filter(|id| !site.engines.iter().any(|(held, _)| held == *id)) {
        let label = format!("{} (not available)", crate::content::engine_label(gone));
        choices.push(choice(&label, Some(gone)));
    }
    group("Open with", choices)
}

fn zoom(site: &Record) -> SettingsView {
    let now = site.settings.zoom.unwrap_or(PAGE_ZOOM_DEFAULT);
    let to = |scale| {
        let origin = site.origin.clone();
        Command::Zoom { origin, scale }
    };
    let step = |larger| next_page_zoom(now, larger).map(|scale| to(Some(scale)));
    let value = el::<_, SettingsState, ()>("div", percent(now)).attr("role", "status");
    let unset = Some(site.settings.zoom.is_none());
    group(
        "Zoom",
        vec![
            press("Smaller", "Smaller zoom", None, step(false)),
            Box::new(value),
            press("Larger", "Larger zoom", None, step(true)),
            press("Default", "Default zoom", unset, Some(to(None))),
        ],
    )
}

fn cookie_row(origin: &str, cookie: &Cookie) -> SettingsView {
    let edit = ProfileEdit::RemoveCookie {
        origin: origin.to_owned(),
        engine: cookie.engine.clone(),
        cookie: cookie.id.clone(),
    };
    let name = format!("Remove the cookie {}", cookie.id.name);
    let remove = press("Remove", &name, None, Some(Command::Profile(edit)));
    Box::new(
        el::<_, SettingsState, ()>("div", (note(cookie.about.clone()), remove))
            .attr("class", "pack-switch-row"),
    )
}

fn capitalized(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

fn group(label: &str, controls: Vec<SettingsView>) -> SettingsView {
    let row = |rows| el::<_, SettingsState, ()>("div", rows).attr("class", "pack-switch-row");
    if label.is_empty() {
        return Box::new(row((None, controls)));
    }
    let title = el::<_, SettingsState, ()>("div", label.to_owned());
    let title = Some(title.attr("class", "pack-switch-label"));
    Box::new(
        row((title, controls))
            .attr("role", "group")
            .attr("aria-label", label.to_owned()),
    )
}

#[cfg(test)]
#[path = "site_controls_tests.rs"]
mod tests;

fn press(label: &str, name: &str, pressed: Option<bool>, command: Option<Command>) -> SettingsView {
    let disabled = command.is_none();
    let control = button(
        label,
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            if let Some(command) = &command {
                state
                    .live_settings
                    .request_action(Action::Site(command.clone()));
            }
        },
    )
    .attr("aria-label", name.to_owned())
    .attr("aria-disabled", if disabled { "true" } else { "false" })
    .attr("class", "setting-apply pack-switch");
    match pressed {
        Some(true) => Box::new(control.attr("aria-pressed", "true")),
        Some(false) => Box::new(control.attr("aria-pressed", "false")),
        None => Box::new(control),
    }
}
