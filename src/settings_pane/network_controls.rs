use pandect::ProxyChoice;

use super::choice_controls::{group, on_off, press};
use super::command_pack_controls::line;
use super::network_form::{Fields, NetworkForm};
use super::site_data_controls::note;
use super::*;
use crate::action::Action;
use crate::network::{
    Command, Listing, SECTION, check_fixed, check_kept, check_script, check_service, name_services,
};

const OFFLINE: &str = "While it is on, only pages that are kept on this computer open.";
const HELD_OFFLINE: &str =
    "Turnstone was started with TURNSTONE_OFFLINE, so it stays offline until it is closed.";
const PRIVATE: &str = "Turned on, one service is asked for them, over an encrypted connection.";
const PEERS: &str = "Places and connections between your devices use no proxy, and offline mode does not stop them.";

pub(super) fn view(state: &SettingsState) -> SettingsView {
    let listing = state.live_settings.network();
    let form = &state.network;
    let mut rows = offline(&listing);
    rows.extend(proxy(&listing, form));
    rows.extend(names(&listing, form));
    rows.push(note(exceptions(&listing.web_views)));
    if cfg!(feature = "peers") {
        rows.push(note(PEERS.into()));
    }
    let title = el::<_, SettingsState, ()>("div", "Network");
    Box::new(
        el::<_, SettingsState, ()>("section", (title.attr("class", "list-section-title"), rows))
            .attr("aria-label", "Network")
            .attr("class", "settings-section")
            .attr("data-section", SECTION),
    )
}

fn exceptions(web_views: &[String]) -> String {
    let small = "Gemini, Gopher and the other small protocols";
    match web_views {
        [] => format!("{small} use neither the proxy nor the private name lookup."),
        some => format!(
            "{small}, and pages in a web view ({}), use neither the proxy nor the private name lookup.",
            some.join(", ")
        ),
    }
}

fn offline(listing: &Listing) -> Vec<SettingsView> {
    let label = "Offline mode";
    let action = |on| Action::Network(Command::Offline(on));
    let (controls, about) = match listing.held_offline {
        true => (
            vec![press("On", "Offline mode: On", Some(true), None)],
            HELD_OFFLINE,
        ),
        false => (
            on_off(label, Some(listing.offline()), action).into(),
            OFFLINE,
        ),
    };
    vec![group(label, controls), note(about.into())]
}

fn proxy(listing: &Listing, form: &NetworkForm) -> Vec<SettingsView> {
    let mut choices = vec![
        choice("Same as this computer", ProxyChoice::System, None),
        choice("None", ProxyChoice::None, None),
        choice("My own\u{2026}", ProxyChoice::Fixed, Some(Fields::Proxy)),
    ];
    if fetch::network_choice::RUNS_SCRIPTS {
        choices.push(choice(
            "A script\u{2026}",
            ProxyChoice::Script,
            Some(Fields::Script),
        ));
    }
    let choices = choices.into_iter().map(|choice| choice(listing, form));
    let mut rows = vec![
        group("Proxy", choices.collect()),
        line(listing.proxy_in_use()),
    ];
    match form.open {
        Some(Fields::Proxy) => rows.extend(own_proxy(form)),
        Some(Fields::Script) => rows.extend(own_script(form)),
        _ => {},
    }
    if listing.chosen.proxy == ProxyChoice::Script {
        rows.push(either(
            "If the script can't be read",
            ["Stop loading", "Go without a proxy"],
            listing.chosen.script.or_direct,
            Command::ScriptOrDirect,
        ));
    }
    rows
}

type Choice = Box<dyn FnOnce(&Listing, &NetworkForm) -> SettingsView>;

fn choice(label: &'static str, choice: ProxyChoice, fields: Option<Fields>) -> Choice {
    Box::new(move |listing, form| {
        let chosen = listing.chosen.proxy == choice;
        let opened = fields.is_some() && form.open == fields;
        let kept = listing.chosen.clone();
        let control = button(
            label,
            move |state: &mut SettingsState, _: cambium::PointerClick| {
                state.network.show(fields.filter(|_| !opened), &kept);
                if !chosen && check_kept(&kept, choice).is_ok() {
                    ask(state, Command::Proxy(choice));
                }
            },
        )
        .attr(
            "aria-label",
            format!("Proxy: {}", label.trim_end_matches('\u{2026}')),
        )
        .attr("aria-pressed", truth(chosen))
        .attr("class", "setting-apply pack-switch");
        match fields {
            Some(_) => Box::new(control.attr("aria-expanded", truth(opened))),
            None => Box::new(control),
        }
    })
}

fn own_proxy(form: &NetworkForm) -> Vec<SettingsView> {
    let typed = form.proxy();
    let checked = check_fixed(&typed);
    let empty = typed.address.trim().is_empty() && typed.for_https.trim().is_empty();
    let mut rows = vec![
        note("Its address, such as proxy.example:3128 or socks5://proxy.example:1080".into()),
        field("Address of the proxy", |state| &mut state.network.address),
        note("Another proxy for https pages, if there is one".into()),
        field("Proxy for https pages", |state| {
            &mut state.network.for_https
        }),
        note("Addresses to reach without the proxy, such as tree.example or *.tree.example".into()),
        field("Addresses without the proxy", |state| {
            &mut state.network.except
        }),
    ];
    rows.extend(problem(checked, empty));
    rows.push(take(
        "Use this proxy",
        checked.map(|()| Command::Fixed(typed)),
    ));
    rows
}

fn own_script(form: &NetworkForm) -> Vec<SettingsView> {
    let typed = form.script.text().to_string();
    let checked = check_script(&typed);
    let mut rows = vec![
        note("Its address, or the path of a file on this computer".into()),
        field("Address of the proxy script", |state| {
            &mut state.network.script
        }),
    ];
    rows.extend(problem(checked, typed.trim().is_empty()));
    rows.push(take(
        "Use this script",
        checked.map(|()| Command::Script(typed)),
    ));
    rows
}

fn names(listing: &Listing, form: &NetworkForm) -> Vec<SettingsView> {
    let label = "Private name lookup";
    let names = &listing.chosen.names;
    let shown = form.open == Some(Fields::Services);
    let known = check_service(&names.service).is_ok();
    let kept = listing.chosen.clone();
    let on = button(
        "On",
        move |state: &mut SettingsState, _: cambium::PointerClick| match known {
            true => ask(state, Command::Names(true)),
            false => state.network.show(Some(Fields::Services), &kept),
        },
    )
    .attr("aria-label", "Private name lookup: On")
    .attr("aria-pressed", truth(names.on))
    .attr("class", "setting-apply pack-switch");
    let off = Action::Network(Command::Names(false));
    let kept = listing.chosen.clone();
    let choose = button(
        if shown {
            "Hide services"
        } else {
            "Choose a service"
        },
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            let fields = (!shown).then_some(Fields::Services);
            state.network.show(fields, &kept);
        },
    )
    .attr("aria-expanded", truth(shown))
    .attr("class", "setting-apply pack-switch");
    let controls: Vec<SettingsView> = vec![
        Box::new(on),
        press(
            "Off",
            "Private name lookup: Off",
            Some(!names.on),
            Some(off),
        ),
        Box::new(choose),
    ];
    let mut rows = vec![group(label, controls), line(listing.names_in_use())];
    if !names.on {
        rows.push(note(PRIVATE.into()));
    }
    if shown {
        rows.extend(services(listing, form));
    }
    if names.on {
        rows.push(either(
            "If the service doesn't answer",
            ["Stop loading", "Ask this computer"],
            names.or_system,
            Command::NamesOrSystem,
        ));
    }
    rows
}

fn services(listing: &Listing, form: &NetworkForm) -> Vec<SettingsView> {
    let names = &listing.chosen.names;
    let offered = name_services().iter().flat_map(|service| {
        let used = names.on && names.service == service.address;
        let command = Command::NameService(service.address.clone());
        let label = format!("Use {}", service.name);
        let control = press("Use", &label, Some(used), Some(Action::Network(command)));
        [
            group(&service.name, vec![control]),
            note(service.about.clone()),
        ]
    });
    let mut rows: Vec<_> = offered.collect();
    let typed = form.service.text().to_string();
    let checked = check_service(&typed);
    rows.push(note("Another service, by its https address".into()));
    rows.push(field("Address of another name service", |state| {
        &mut state.network.service
    }));
    rows.extend(problem(checked, typed.trim().is_empty()));
    rows.push(take(
        "Use this service",
        checked.map(|()| Command::NameService(typed)),
    ));
    rows
}

fn either(
    label: &str,
    answers: [&str; 2],
    second: bool,
    command: impl Fn(bool) -> Command,
) -> SettingsView {
    let [stop, go] = answers;
    let controls = [(stop, false), (go, true)].map(|(answer, to)| {
        let name = format!("{label}: {answer}");
        let action = Action::Network(command(to));
        press(answer, &name, Some(second == to), Some(action))
    });
    group(label, controls.into())
}

fn field(
    name: &'static str,
    typed: fn(&mut SettingsState) -> &mut cambium::TextInput,
) -> SettingsView {
    let input = cambium::lens(
        move |input: &mut cambium::TextInput| {
            cambium::text_field_typed(input).attr("aria-label", name)
        },
        typed,
    );
    Box::new(el::<_, SettingsState, ()>("div", input).attr("class", "pane-input"))
}

fn problem(checked: Result<(), &str>, empty: bool) -> Option<SettingsView> {
    let problem = checked.err().filter(|_| !empty)?;
    Some(note(problem.to_owned()))
}

fn take(label: &'static str, command: Result<Command, &'static str>) -> SettingsView {
    let disabled = command.is_err();
    let control = button(
        label,
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            if let Ok(command) = &command {
                state.network.open = None;
                ask(state, command.clone());
                ask(state, Command::Show);
            }
        },
    )
    .attr("aria-disabled", truth(disabled))
    .attr("class", "setting-apply pack-switch");
    group("", vec![Box::new(control)])
}

fn ask(state: &SettingsState, command: Command) {
    state.live_settings.request_action(Action::Network(command));
}

fn truth(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

#[cfg(test)]
#[path = "network_controls_tests.rs"]
mod tests;
