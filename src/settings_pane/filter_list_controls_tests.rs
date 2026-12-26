use std::sync::Arc;

use super::*;
use crate::filter_lists::Choices;
use crate::settings_pane::section_bench::SectionBench;

fn bench() -> SectionBench {
    let mut bench = SectionBench::new(SECTION);
    publish(&mut bench, &ApplicationSettings::default(), false);
    bench
}

fn publish(bench: &mut SectionBench, settings: &ApplicationSettings, checking: bool) {
    bench.live.publish_filter_lists(Listing {
        choices: Arc::new(Choices::of(settings)),
        states: Vec::new(),
        checking,
    });
    bench.pane.sync();
}

#[test]
fn the_section_turns_whole_kinds_on_and_single_lists_when_they_are_shown() {
    let mut bench = bench();
    let content = Purpose::Content;
    let whole = |on| Command::UseKind {
        purpose: content,
        on,
    };
    for (name, command) in [
        ("Ads and trackers: On", whole(true)),
        ("Ads and trackers: Off", whole(false)),
        ("Keep lists up to date: Off", Command::Update(false)),
        ("Check now, all filter lists", Command::CheckNow),
    ] {
        assert_eq!(bench.press(name), [Action::FilterLists(command)], "{name}");
    }
    assert!(bench.text().contains("2 lists, 0 rules"));
    assert!(bench.found("EasyList: On").is_empty());
    assert!(bench.press("Ads and trackers: choose lists").is_empty());
    let actions = bench.press("EasyList: On");
    assert!(
        matches!(&actions[..], [Action::FilterLists(Command::Use { address, on: true })]
            if address.ends_with("/easylist.txt")),
        "{actions:?}"
    );
    assert!(bench.press("Ads and trackers: hide lists").is_empty());
    assert!(bench.found("EasyList: On").is_empty());
}

#[test]
fn another_list_is_added_once_its_address_is_whole() {
    let mut bench = bench();
    bench.press("Dangerous sites: choose lists");
    let add = |bench: &mut SectionBench, typed: &str| {
        let typed = cambium::TextInput::new(typed);
        bench.pane.runner.update(|state| state.list_address = typed);
        bench.press_text("Add list")
    };
    assert!(add(&mut bench, "https://lists.exa").is_empty());
    let address = "https://lists.example/mine.txt".to_owned();
    let purpose = Purpose::Badware;
    let command = Command::Add {
        address: address.clone(),
        purpose,
    };
    let added = add(&mut bench, &address);
    assert_eq!(added, [Action::FilterLists(command.clone())]);
    let mut settings = ApplicationSettings::default();
    command.change(&mut settings).unwrap();
    publish(&mut bench, &settings, true);
    let name = "Remove the list lists.example/mine.txt";
    assert_eq!(
        bench.press(name),
        [Action::FilterLists(Command::Remove(address))]
    );
    assert!(bench.press("Checking the lists").is_empty());
}
