use std::sync::Arc;

use super::*;
use crate::filter_lists::Choices;
use crate::settings_pane::SettingsPane;

struct Bench {
    live: LiveSettingsHandle,
    pane: SettingsPane,
    _root: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let live = LiveSettingsHandle::new(&ApplicationSettings::default());
        let pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
        let mut bench = Self {
            live,
            pane,
            _root: root,
        };
        bench.publish(&ApplicationSettings::default(), false);
        bench
    }

    fn publish(&mut self, settings: &ApplicationSettings, checking: bool) {
        self.live.publish_filter_lists(Listing {
            choices: Arc::new(Choices::of(settings)),
            states: Vec::new(),
            checking,
        });
        self.pane.sync();
    }

    fn found(&self, name: &str) -> Vec<genet_scripted_dom::NodeId> {
        let button = taproot::Selector::role("button").with_attr("aria-label", name);
        taproot::matching_estimated_fixture(&*self.pane.dom_ref(), &button)
    }

    fn press(&mut self, name: &str) -> Vec<Action> {
        let found = self.found(name);
        assert_eq!(found.len(), 1, "{name}");
        let press = cambium::PointerClick::at((0.0, 0.0));
        let _: Vec<()> = self.pane.runner.dispatch_click(found[0], press);
        self.live.take_actions()
    }

    fn text(&self) -> String {
        let dom = self.pane.dom_ref();
        let section = crate::ui::section_in(&dom, dom.document(), SECTION).unwrap();
        dom.outer_html(section)
    }
}

#[test]
fn the_section_turns_whole_kinds_on_and_single_lists_when_they_are_shown() {
    let mut bench = Bench::new();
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
    let mut bench = Bench::new();
    bench.press("Dangerous sites: choose lists");
    let add = |bench: &mut Bench, typed: &str| {
        let typed = cambium::TextInput::new(typed);
        bench.pane.runner.update(|state| state.list_address = typed);
        let button = taproot::Selector::role("button").containing("Add list");
        let found = taproot::matching_estimated_fixture(&*bench.pane.dom_ref(), &button);
        let press = cambium::PointerClick::at((0.0, 0.0));
        let _: Vec<()> = bench.pane.runner.dispatch_click(found[0], press);
        bench.live.take_actions()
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
    bench.publish(&settings, true);
    let name = "Remove the list lists.example/mine.txt";
    assert_eq!(
        bench.press(name),
        [Action::FilterLists(Command::Remove(address))]
    );
    assert!(bench.press("Checking the lists").is_empty());
}
