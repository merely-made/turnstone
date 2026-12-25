use fetch::Purpose;
use jiff::tz::TimeZone;

use super::choice_controls::{group, on_off, press};
use super::command_pack_controls::line;
use super::site_data_controls::note;
use super::*;
use crate::action::Action;
use crate::filter_lists::{Choice, Command, Listing, SECTION, typed_address};

pub(super) fn view(state: &SettingsState) -> SettingsView {
    let title = el::<_, SettingsState, ()>("div", "Filter lists");
    let rows = match state.live_settings.filter_lists() {
        Some(listing) => rows(&listing, state),
        None => vec![note("The folder for filter lists can't be used.".into())],
    };
    Box::new(
        el::<_, SettingsState, ()>("section", (title.attr("class", "list-section-title"), rows))
            .attr("aria-label", "Filter lists")
            .attr("class", "settings-section")
            .attr("data-section", SECTION),
    )
}

fn rows(listing: &Listing, state: &SettingsState) -> Vec<SettingsView> {
    let mut rows = vec![note(
        "Pages are checked against these lists on this computer. No address you open is sent anywhere."
            .into(),
    )];
    rows.extend(kind(listing, state, Purpose::Badware));
    rows.extend(kind(listing, state, Purpose::Content));
    rows.push(note(
        "Pages in a web view follow these lists too. The Inspector names what a web view loads without asking."
            .into(),
    ));
    let mut updates: Vec<_> = on_off(
        "Keep lists up to date",
        Some(listing.choices.update),
        |on| Action::FilterLists(Command::Update(on)),
    )
    .into();
    updates.push(match listing.checking {
        true => press("Checking…", "Checking the lists", None, None),
        false => press(
            "Check now",
            "Check now, all filter lists",
            None,
            Some(Action::FilterLists(Command::CheckNow)),
        ),
    });
    rows.push(group("Keep up to date", updates));
    rows
}

fn label(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Badware => "Dangerous sites",
        Purpose::Content => "Ads and trackers",
    }
}

fn kind(listing: &Listing, state: &SettingsState, purpose: Purpose) -> Vec<SettingsView> {
    let label = label(purpose);
    let mut choices: Vec<_> = on_off(label, listing.choices.kind(purpose), |on| {
        Action::FilterLists(Command::UseKind { purpose, on })
    })
    .into();
    let shown = state.shown_lists == Some(purpose);
    let choose = if shown { "Hide lists" } else { "Choose lists" };
    let name = format!("{label}: {}", choose.to_lowercase());
    let choose = button(
        choose,
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            state.shown_lists = (!shown).then_some(purpose);
            state.list_address = cambium::TextInput::new("");
        },
    )
    .attr("aria-label", name)
    .attr("aria-expanded", if shown { "true" } else { "false" })
    .attr("class", "setting-apply pack-switch");
    choices.push(Box::new(choose));
    let mut rows = vec![group(label, choices), line(listing.summary(purpose))];
    if shown {
        let zone = TimeZone::system();
        let lists = listing.choices.lists.iter();
        for list in lists.filter(|list| list.purpose == purpose) {
            rows.extend(list_rows(listing, list, &zone));
        }
        rows.extend(add_list(state, purpose));
    }
    rows
}

fn list_rows(listing: &Listing, list: &Choice, zone: &TimeZone) -> [SettingsView; 2] {
    let name = listing.name(list);
    let address = || list.address.clone();
    let mut controls: Vec<_> = on_off(&name, Some(list.on), |on| {
        let address = address();
        Action::FilterLists(Command::Use { address, on })
    })
    .into();
    if list.added {
        let remove = Action::FilterLists(Command::Remove(address()));
        let aria = format!("Remove the list {name}");
        controls.push(press("Remove", &aria, None, Some(remove)));
    }
    [group(&name, controls), note(listing.facts(list, zone))]
}

fn add_list(state: &SettingsState, purpose: Purpose) -> [SettingsView; 3] {
    let field = cambium::lens(
        |input: &mut cambium::TextInput| {
            cambium::text_field_typed(input).attr("aria-label", "Address of another list")
        },
        |state: &mut SettingsState| &mut state.list_address,
    );
    let typed = typed_address(&state.list_address.text());
    let disabled = typed.is_none();
    let add = button(
        "Add list",
        move |state: &mut SettingsState, _: cambium::PointerClick| {
            if let Some(address) = typed.clone() {
                state.list_address = cambium::TextInput::new("");
                let command = Command::Add { address, purpose };
                let action = Action::FilterLists(command);
                state.live_settings.request_action(action);
            }
        },
    )
    .attr("aria-disabled", if disabled { "true" } else { "false" })
    .attr("class", "setting-apply pack-switch");
    [
        note("Another list in EasyList or hosts format, by its address".into()),
        Box::new(el::<_, SettingsState, ()>("div", field).attr("class", "pane-input")),
        group("", vec![Box::new(add)]),
    ]
}

#[cfg(test)]
#[path = "filter_list_controls_tests.rs"]
mod tests;
