use std::time::{Duration, SystemTime};

use fetch::ListFacts;

use super::*;

const MINE: &str = "https://lists.example/mine.txt";

fn after(commands: &[Command]) -> ApplicationSettings {
    let mut settings = ApplicationSettings::default();
    for command in commands {
        command.change(&mut settings).unwrap();
    }
    settings
}

fn kind(purpose: Purpose, on: bool) -> Command {
    Command::UseKind { purpose, on }
}

fn add(address: &str, purpose: Purpose) -> Command {
    let address = address.to_owned();
    Command::Add { address, purpose }
}

#[test]
fn every_offered_list_has_an_address_of_its_own() {
    let addresses: std::collections::BTreeSet<_> = OFFERED
        .offers()
        .map(|(_, offer)| offer.address.as_str())
        .collect();
    assert_eq!(addresses.len(), OFFERED.offers().count());
    for address in addresses {
        assert_eq!(typed_address(address).as_deref(), Some(address));
    }
}

#[test]
fn the_lists_of_dangerous_sites_are_on_from_the_start_and_the_others_off() {
    let choices = Choices::of(&ApplicationSettings::default());
    assert_eq!(choices.kind(Purpose::Badware), Some(true));
    assert_eq!(choices.kind(Purpose::Content), Some(false));
    assert!(choices.any_on() && choices.update);
    let wanted = choices.wanted();
    assert!(wanted.iter().all(|list| list.purpose == Purpose::Badware));
    assert_eq!(
        wanted.len(),
        choices.lists.iter().filter(|list| list.on).count()
    );
}

#[test]
fn the_settings_hold_only_what_differs_from_the_start() {
    let on = kind(Purpose::Content, true);
    let settings = after(&[on.clone(), kind(Purpose::Badware, false)]);
    let choices = Choices::of(&settings);
    assert_eq!(choices.kind(Purpose::Content), Some(true));
    assert_eq!(choices.kind(Purpose::Badware), Some(false));
    assert!(settings.filter_lists.values().any(|held| held.badware));
    let back = after(&[on, kind(Purpose::Content, false)]);
    assert_eq!(back, ApplicationSettings::default());
    let one = choices.lists.iter().find(|list| list.usual).unwrap();
    let mut settings = settings;
    let one = Command::Use {
        address: one.address.clone(),
        on: !one.on,
    };
    one.change(&mut settings).unwrap();
    assert_eq!(Choices::of(&settings).kind(Purpose::Badware), None);
}

#[test]
fn turning_a_kind_off_stops_the_added_lists_too() {
    let content = Purpose::Content;
    let mut settings = after(&[add(MINE, content)]);
    let on = |settings: &ApplicationSettings| Choices::of(settings).kind(content);
    let mine = |settings: &ApplicationSettings| settings.filter_lists[MINE].on;
    assert_eq!(on(&settings), None, "one list of the kind is on");
    kind(content, false).change(&mut settings).unwrap();
    assert_eq!(on(&settings), Some(false));
    assert!(!mine(&settings));
    kind(Purpose::Badware, true).change(&mut settings).unwrap();
    assert!(!mine(&settings), "the other kind leaves it alone");
    kind(content, true).change(&mut settings).unwrap();
    assert_eq!(on(&settings), Some(true));
    assert!(mine(&settings));
}

#[test]
fn a_list_can_be_added_by_its_address_turned_off_and_removed() {
    let add = |address: &str| add(address, Purpose::Badware);
    let mut settings = after(&[add(&format!("  {MINE} "))]);
    let mine = |settings: &ApplicationSettings| {
        let lists = Choices::of(settings).lists;
        lists.into_iter().find(|list| list.address == MINE)
    };
    let held = mine(&settings).unwrap();
    assert!(held.on && held.added && held.purpose == Purpose::Badware);
    assert_eq!(held.name, "lists.example/mine.txt");
    let address = MINE.to_owned();
    let off = Command::Use { address, on: false };
    off.change(&mut settings).unwrap();
    assert!(!mine(&settings).unwrap().on);
    Command::Remove(MINE.to_owned())
        .change(&mut settings)
        .unwrap();
    assert_eq!(settings, ApplicationSettings::default());
    assert!(off.change(&mut settings).is_err());
    for wrong in [
        "lists.example/mine.txt",
        "file:///mine.txt",
        "https://lists.example",
    ] {
        assert!(add(wrong).change(&mut settings).is_err(), "{wrong}");
    }
}

#[test]
fn a_listing_says_what_was_read_and_when() {
    let mut settings = after(&[add(MINE, Purpose::Content)]);
    settings.filter_lists.get_mut(MINE).unwrap().on = true;
    let choices = Arc::new(Choices::of(&settings));
    let held = ListState {
        address: MINE.to_owned(),
        facts: ListFacts {
            title: Some("My own list".to_owned()),
            rules: 1,
            ..Default::default()
        },
        bytes: 40,
        checked: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_120_000)),
        failed: None,
    };
    let mut listing = Listing {
        choices,
        states: vec![held],
        checking: false,
    };
    let zone = TimeZone::UTC;
    let lists = listing.choices.clone();
    let mine = lists.lists.iter().find(|list| list.added).unwrap();
    assert_eq!(listing.name(mine), "My own list");
    let facts = listing.facts(mine, &zone);
    assert!(
        facts.starts_with(MINE) && facts.contains("1 rule"),
        "{facts}"
    );
    assert!(facts.contains("checked 24 December 2026 at"), "{facts}");
    assert_eq!(listing.summary(Purpose::Content), "1 list, 1 rule");
    let first = &lists.lists[0];
    assert_eq!(listing.facts(first, &zone), first.about);
    listing.states[0].failed = Some("no answer".to_owned());
    assert!(
        listing
            .facts(mine, &zone)
            .ends_with("could not be read: no answer")
    );
    listing.states[0] = ListState {
        address: MINE.to_owned(),
        ..Default::default()
    };
    assert!(listing.facts(mine, &zone).ends_with("not read yet"));
}
