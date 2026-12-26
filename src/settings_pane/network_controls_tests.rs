use pandect::{FixedProxySettings, NetworkSettings};

use super::*;
use crate::settings_pane::section_bench::SectionBench;

fn bench(chosen: &NetworkSettings) -> SectionBench {
    let mut bench = SectionBench::new(SECTION);
    publish(&mut bench, chosen);
    bench
}

fn publish(bench: &mut SectionBench, chosen: &NetworkSettings) {
    bench.live.publish_network(Listing {
        chosen: chosen.clone(),
        computer: "This computer uses no proxy.".into(),
        ..Listing::default()
    });
    bench.pane.sync();
}

fn network(command: Command) -> Vec<Action> {
    vec![Action::Network(command)]
}

#[test]
fn choices_that_need_no_address_act_at_once() {
    let mut bench = bench(&NetworkSettings::default());
    for (name, command) in [
        ("Offline mode: On", Command::Offline(true)),
        ("Offline mode: Off", Command::Offline(false)),
        ("Proxy: None", Command::Proxy(ProxyChoice::None)),
        ("Private name lookup: Off", Command::Names(false)),
    ] {
        assert_eq!(bench.press(name), network(command), "{name}");
    }
    assert!(bench.press("Proxy: Same as this computer").is_empty());
    let text = bench.text();
    assert!(text.contains("This computer uses no proxy."), "{text}");
    assert!(!text.contains("web view"), "{text}");
}

#[test]
fn an_own_proxy_is_used_once_its_address_can_be_read() {
    let mut bench = bench(&NetworkSettings::default());
    assert!(
        bench.press("Proxy: My own").is_empty(),
        "nothing is known yet"
    );
    let mut take = |address: &str| {
        let typed = cambium::TextInput::new(address);
        let runner = &mut bench.pane.runner;
        runner.update(|state| state.network.address = typed);
        let text = bench.text();
        (bench.press_text("Use this proxy"), text)
    };
    let (actions, text) = take("");
    assert!(actions.is_empty() && !text.contains("not the address"));
    let (actions, text) = take("ann:secret@proxy.example");
    assert!(actions.is_empty() && text.contains("no names or passwords"));
    let (actions, _) = take("proxy.example:3128");
    let fixed = FixedProxySettings {
        address: "proxy.example:3128".into(),
        ..Default::default()
    };
    let taken = [Command::Fixed(fixed.clone()), Command::Show];
    assert_eq!(actions, taken.map(Action::Network));
    assert!(!bench.text().contains("Address of the proxy"), "it closes");

    let kept = NetworkSettings {
        fixed,
        ..Default::default()
    };
    publish(&mut bench, &kept);
    let choose = network(Command::Proxy(ProxyChoice::Fixed));
    assert_eq!(bench.press("Proxy: My own"), choose);
    assert!(bench.text().contains("proxy.example:3128"));
    let chosen = NetworkSettings {
        proxy: ProxyChoice::Fixed,
        ..kept
    };
    publish(&mut bench, &chosen);
    assert!(bench.press("Proxy: My own").is_empty(), "it only closes");
    assert!(!bench.text().contains("Address of the proxy"));
}

#[test]
fn a_name_service_is_chosen_before_the_lookup_is_turned_on() {
    let mut bench = bench(&NetworkSettings::default());
    assert!(bench.press("Private name lookup: On").is_empty());
    let service = &name_services()[0];
    let choose = Command::NameService(service.address.clone());
    let name = format!("Use {}", service.name);
    assert_eq!(bench.press(&name), network(choose.clone()));
    let mut settings = ApplicationSettings::default();
    choose.change(&mut settings).unwrap();
    publish(&mut bench, &settings.network);
    let answer = "If the service doesn't answer: Ask this computer";
    assert_eq!(bench.press(answer), network(Command::NamesOrSystem(true)));
    settings.network.names.on = false;
    publish(&mut bench, &settings.network);
    assert!(bench.press_text("Hide services").is_empty());
    assert!(bench.found(&name).is_empty());
    let on = bench.press("Private name lookup: On");
    assert_eq!(on, network(Command::Names(true)));
}

#[test]
fn what_does_not_follow_the_choice_is_named() {
    let bench = bench(&NetworkSettings::default());
    bench.live.publish_network(Listing {
        web_views: vec!["Servo".into(), "Chromium".into()],
        held_offline: true,
        ..Listing::default()
    });
    let mut bench = bench;
    bench.pane.sync();
    let text = bench.text();
    assert!(
        text.contains("pages in a web view (Servo, Chromium)"),
        "{text}"
    );
    assert!(text.contains("TURNSTONE_OFFLINE"), "{text}");
    assert!(bench.press("Offline mode: On").is_empty());
    assert!(bench.found("Offline mode: Off").is_empty());
}
