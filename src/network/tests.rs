use fetch::network_choice::FixedProxies;

use super::*;

fn fixed(address: &str, for_https: &str) -> FixedProxySettings {
    FixedProxySettings {
        address: address.to_owned(),
        for_https: for_https.to_owned(),
        except: " tree.example ".to_owned(),
    }
}

#[test]
fn a_proxy_is_taken_once_its_address_can_be_read() {
    let mut settings = ApplicationSettings::default();
    let choose = Command::Proxy(ProxyChoice::Fixed);
    assert!(
        choose.change(&mut settings).is_err(),
        "nothing is typed yet"
    );
    for typed in [
        fixed("", ""),
        fixed("proxy.example:99999", ""),
        fixed("ann:secret@proxy.example:3128", ""),
        fixed("proxy.example:3128", "ftp://proxy.example"),
    ] {
        let refused = Command::Fixed(typed.clone()).change(&mut settings);
        let why = refused.expect_err(&typed.address);
        assert!(!why.contains("secret"), "{why}");
    }
    assert_eq!(settings.network, NetworkSettings::default());

    let typed = fixed(" proxy.example:3128 ", " socks5://proxy.example:1080");
    Command::Fixed(typed).change(&mut settings).unwrap();
    let kept = settings.network.clone();
    assert_eq!(kept.proxy, ProxyChoice::Fixed);
    assert_eq!(kept.fixed.address, "proxy.example:3128");
    assert_eq!(kept.fixed.for_https, "socks5://proxy.example:1080");
    assert_eq!(kept.fixed.except, "tree.example");

    let none = Command::Proxy(ProxyChoice::None);
    none.change(&mut settings).unwrap();
    assert_eq!(settings.network.fixed, kept.fixed, "typed text stays");
    choose.change(&mut settings).unwrap();
    assert_eq!(settings.network, kept);
}

#[test]
fn a_script_and_a_name_service_are_taken_by_their_address() {
    let mut settings = ApplicationSettings::default();
    for refused in [
        Command::Script("proxy.pac".to_owned()),
        Command::Script("https://ann:secret@tree.example/proxy.pac".to_owned()),
        Command::NameService("http://names.example/dns-query".to_owned()),
        Command::NameService("https://ann:secret@names.example/".to_owned()),
        Command::Names(true),
    ] {
        let why = refused.change(&mut settings).unwrap_err();
        assert!(!why.contains("secret"), "{why}");
    }
    assert_eq!(settings.network, NetworkSettings::default());
    let script = "https://tree.example/proxy.pac";
    for command in [
        Command::Script(format!(" {script}")),
        Command::ScriptOrDirect(true),
        Command::NameService("names.example ".to_owned()),
        Command::NamesOrSystem(true),
        Command::Offline(true),
    ] {
        command.change(&mut settings).unwrap();
    }
    let kept = &settings.network;
    assert_eq!(kept.proxy, ProxyChoice::Script);
    assert_eq!(kept.script.address, script);
    assert_eq!(kept.names.service, "names.example");
    assert!(kept.names.on && kept.names.or_system && kept.script.or_direct && kept.offline);
    Command::Names(false).change(&mut settings).unwrap();
    Command::Names(true).change(&mut settings).unwrap();
    assert!(settings.network.names.on, "the service is still known");
}

#[test]
fn every_offered_name_service_can_be_used() {
    assert!(!name_services().is_empty());
    for service in name_services() {
        assert_eq!(check_service(&service.address), Ok(()), "{}", service.name);
        let mut chosen = NetworkSettings::default();
        chosen.names.on = true;
        chosen.names.service = service.address.clone();
        let listing = Listing {
            chosen,
            ..Listing::default()
        };
        let text = listing.names_in_use();
        assert!(text.starts_with(&service.name), "{text}");
    }
}

#[test]
fn the_network_follows_what_is_chosen() {
    let network = Arc::new(Network::default());
    let page = Url::parse("https://tree.example/").unwrap();
    let near = Url::parse("http://127.0.0.1:8080/").unwrap();
    let mut chosen = NetworkSettings::default();
    chosen.names.on = true;
    chosen.names.service = name_services()[0].address.clone();
    let mut reach = Reach::open(network.clone(), &chosen);
    let held = crate::offline::enabled();
    assert_eq!(network.reaches(&page), !held);
    assert!(!reach.follow(&chosen), "nothing changed");
    chosen.offline = true;
    assert!(reach.follow(&chosen));
    assert!(!network.reaches(&page));
    assert!(network.reaches(&near));
    assert!(reach.listing().offline());
    chosen.offline = false;
    assert!(reach.follow(&chosen));
    assert_eq!(network.reaches(&page), !held);
    assert!(!reach.listing().computer.is_empty());
}

#[test]
fn the_text_names_the_proxy_that_is_used() {
    let mut listing = Listing {
        computer: "This computer uses no proxy.".to_owned(),
        ..Listing::default()
    };
    assert_eq!(listing.proxy_in_use(), "This computer uses no proxy.");
    listing.chosen.proxy = ProxyChoice::Fixed;
    let unreadable = "The address typed here can't be read, so no website opens.";
    assert_eq!(listing.proxy_in_use(), unreadable);
    listing.chosen.fixed.address = "proxy.example:3128".to_owned();
    assert_eq!(listing.proxy_in_use(), "Proxy in use: proxy.example:3128");
    listing.chosen.fixed.for_https = "other.example".to_owned();
    let both = "Proxies in use: proxy.example:3128, and other.example for https pages";
    assert_eq!(listing.proxy_in_use(), both);
}

#[test]
fn the_computers_own_settings_are_put_into_words() {
    let text = |proxies| describe(&SystemSettings::Fixed(proxies));
    let none = FixedProxies::default();
    assert_eq!(text(none.clone()), "This computer uses no proxy.");
    let plain = FixedProxies {
        plain: read_proxy("one.example:1"),
        ..none.clone()
    };
    let only = "This computer uses the proxy one.example:1 for http pages";
    assert_eq!(text(plain.clone()), only);
    let same = FixedProxies {
        secure: read_proxy("one.example:1"),
        ..plain.clone()
    };
    assert_eq!(text(same), "This computer uses the proxy one.example:1");
    let all = FixedProxies {
        other: read_proxy("two.example:2"),
        ..plain
    };
    let two = "This computer uses the proxies one.example:1 for http pages, two.example:2 for everything else";
    assert_eq!(text(all), two);
    let script = Url::parse("https://ann:secret@tree.example/proxy.pac").unwrap();
    let text = describe(&SystemSettings::Script(script, none));
    assert!(text.contains("https://tree.example/proxy.pac"), "{text}");
    assert!(!text.contains("secret"), "{text}");
}
