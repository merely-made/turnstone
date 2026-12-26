use inker::{PermissionDescriptor, PermissionState};
use netfetcher::CookieId;

use super::*;
use crate::settings_pane::SettingsPane;

const SITE: &str = "https://example.test";

struct Bench {
    live: LiveSettingsHandle,
    pane: SettingsPane,
    _root: tempfile::TempDir,
}

impl Bench {
    fn new(listing: Listing) -> Self {
        let root = tempfile::tempdir().unwrap();
        let live = LiveSettingsHandle::new(&ApplicationSettings::default());
        let pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
        let mut bench = Self {
            live,
            pane,
            _root: root,
        };
        bench.publish(listing);
        bench
    }

    fn publish(&mut self, listing: Listing) {
        self.live.publish_sites(listing);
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

fn record() -> Record {
    Record {
        origin: SITE.into(),
        domain: "example.test".into(),
        on_map: false,
        settings: Default::default(),
        engines: vec![("test.web".into(), "Weld".into())],
        permissions: vec![(PermissionDescriptor::Camera, PermissionState::Prompt)],
        cookies: vec![Cookie {
            engine: None,
            id: id(),
            about: "sid · example.test".into(),
        }],
        elsewhere: vec!["Weld keeps its own cookies.".into()],
        stored: vec!["https://example.test · 3 items, 30 bytes".into()],
    }
}

fn id() -> CookieId {
    CookieId {
        name: "sid".into(),
        domain: "example.test".into(),
        host_only: true,
        path: "/".into(),
    }
}

fn shown(record: Record) -> Listing {
    let record = Some(record);
    Listing {
        record,
        ..Default::default()
    }
}

#[test]
fn the_list_finds_a_site_and_offers_a_typed_one() {
    let row = |origin: &str| (origin.to_owned(), "1 cookie".to_owned());
    let sites = vec![row("https://a.test"), row("https://b.test")];
    let mut bench = Bench::new(Listing {
        sites,
        record: None,
    });
    let text = bench.text();
    assert!(text.contains("https://a.test") && text.contains("https://b.test"));
    let filter = |bench: &mut Bench, typed: &str| {
        let typed = cambium::TextInput::new(typed);
        bench.pane.runner.update(|state| state.site_filter = typed);
        bench.text()
    };
    let text = filter(&mut bench, "b.te");
    assert!(!text.contains("https://a.test") && text.contains("https://b.test"));
    let text = filter(&mut bench, "new.test");
    assert!(text.contains("https://new.test") && !text.contains("https://b.test"));
    let text = filter(&mut bench, "nothing");
    assert!(text.contains("No site here matches this"));
}

#[test]
fn every_part_of_a_record_can_be_changed_there() {
    let mut bench = Bench::new(shown(record()));
    let origin = || SITE.to_owned();
    let permission = PermissionDescriptor::Camera;
    let state = PermissionState::Denied;
    let viewer = Some("test.web".to_owned());
    let policy = NewWindows::Open;
    for (name, command) in [
        ("Show all sites", Command::List),
        (
            "Open with: Weld",
            Command::OpenWith {
                origin: origin(),
                viewer,
            },
        ),
        (
            "Larger zoom",
            Command::Zoom {
                origin: origin(),
                scale: Some(1.1),
            },
        ),
        (
            "New windows: Open them",
            Command::NewWindows {
                origin: origin(),
                policy,
            },
        ),
        (
            "Block: camera",
            Command::Profile(ProfileEdit::Permission {
                origin: origin(),
                permission,
                state,
            }),
        ),
        (
            "Remove the cookie sid",
            Command::Profile(ProfileEdit::RemoveCookie {
                origin: origin(),
                engine: None,
                cookie: id(),
            }),
        ),
        ("Put on the map", Command::PutOnMap(origin())),
        ("Forget https://example.test", Command::Forget(origin())),
    ] {
        assert_eq!(bench.press(name), [Action::Site(command)], "{name}");
    }
    let text = bench.text();
    assert!(text.contains("Weld keeps its own cookies."));
    assert!(text.contains("https://example.test · 3 items, 30 bytes"));
    assert!(!text.contains("Nothing in the engines"));
}

#[test]
fn a_record_marks_what_holds_and_names_an_engine_that_is_gone() {
    let mut site = record();
    site.settings.viewer = Some("gone.web".into());
    site.settings.zoom = Some(5.0);
    site.on_map = true;
    let mut bench = Bench::new(shown(site));
    let pressed = |bench: &Bench, name: &str| {
        let dom = bench.pane.dom_ref();
        let found = bench.found(name);
        assert_eq!(found.len(), 1, "{name}");
        let namespace = layout_dom_api::Namespace::default();
        dom.attribute(found[0], &namespace, &"aria-pressed".into()) == Some("true")
    };
    assert!(!pressed(&bench, "Open with: Default"));
    assert!(!pressed(&bench, "Default zoom"));
    assert!(pressed(&bench, "New windows: Ask"));
    assert!(pressed(&bench, "Ask: camera"));
    assert!(bench.text().contains("(not available)"));
    assert!(bench.press("Larger zoom").is_empty(), "500% is the largest");
    assert_eq!(bench.found("Show on the map").len(), 1);
}

#[test]
fn a_press_keeps_the_focus_on_the_choice_that_was_made() {
    let mut bench = Bench::new(shown(record()));
    let node = bench.found("New windows: Block them")[0];
    bench.pane.runner.set_focus(Some(node));
    let mut site = record();
    site.settings.new_windows = NewWindows::Block;
    bench.publish(shown(site));
    assert_eq!(bench.pane.runner.focus(), Some(node));
    assert_eq!(bench.found("New windows: Block them"), [node]);
}
