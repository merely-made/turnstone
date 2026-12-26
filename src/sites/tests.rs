use super::*;

const SITE: &str = "https://www.example.test";

fn cookie(name: &str, domain: &str) -> CookieRecord {
    CookieRecord {
        name: name.into(),
        value: "a secret".into(),
        domain: domain.into(),
        host_only: true,
        path: "/".into(),
        secure: false,
        http_only: false,
        same_site: None,
        expires: None,
    }
}

fn settings(site: SiteSettings) -> BTreeMap<String, SiteSettings> {
    BTreeMap::from([(SITE.to_owned(), site)])
}

fn listed(kept: &Kept, jar: Vec<CookieRecord>) -> Listing {
    kept.list(jar, &TimeZone::UTC)
}

#[test]
fn every_site_with_something_kept_is_listed_once() {
    let site = SiteSettings {
        zoom: Some(1.25),
        new_windows: NewWindows::Block,
        ..Default::default()
    };
    let camera = PermissionDescriptor::Camera;
    let kept = Kept {
        settings: settings(site),
        permissions: vec![("https://call.test".into(), camera, PermissionState::Granted)],
        ..Default::default()
    };
    let jar = vec![
        cookie("a", "www.example.test"),
        cookie("b", "example.test"),
        cookie("c", "shop.other.test"),
    ];
    let row = |origin: &str, facts: &str| (origin.to_owned(), facts.to_owned());
    assert_eq!(
        listed(&kept, jar).sites,
        [
            row("https://call.test", "1 permission"),
            row("https://other.test", "1 cookie"),
            row(SITE, "125% · blocks new windows · 2 cookies"),
        ]
    );
}

#[test]
fn what_pages_store_is_listed_with_its_address_and_size() {
    let stored = |origin: &str, inside: Option<&str>, items, databases| Stored {
        origin: origin.into(),
        inside: inside.map(str::to_owned),
        items,
        text: 10 * items as u64,
        databases,
    };
    let kept = |shown: Option<&str>| Kept {
        shown: shown.map(str::to_owned),
        stored: Arc::new(vec![
            stored("file://", None, 1, 0),
            stored("https://ads.test", Some("https://example.test"), 1, 0),
            stored("https://example.test", None, 3, 3 << 20),
            stored("https://other.test:8080", None, 0, 2048),
        ]),
        ..Default::default()
    };
    let row = |origin: &str, facts: &str| (origin.to_owned(), facts.to_owned());
    assert_eq!(
        listed(&kept(None), vec![cookie("a", "example.test")]).sites,
        [
            row("https://ads.test", "10 bytes stored"),
            row("https://example.test", "1 cookie · 3.0 MB stored"),
            row("https://other.test:8080", "2.0 KB stored"),
        ]
    );
    let record = listed(&kept(Some(SITE)), Vec::new()).record.unwrap();
    assert_eq!(
        record.stored,
        [
            "https://ads.test inside https://example.test · 1 item, 10 bytes",
            "https://example.test · 3 items, 30 bytes · databases, 3.0 MB",
        ]
    );
}

#[test]
fn a_record_shows_the_whole_domain_s_cookies_and_never_a_value() {
    let kept = Kept {
        shown: Some(SITE.into()),
        ..Default::default()
    };
    let shared = CookieRecord {
        host_only: false,
        path: "/account".into(),
        secure: true,
        http_only: true,
        same_site: Some(SameSite::Strict),
        expires: Some(1_798_761_600.0),
        ..cookie("session", "example.test")
    };
    let jar = vec![
        shared,
        cookie("theme", "www.example.test"),
        cookie("x", "other.test"),
    ];
    let listing = listed(&kept, jar);
    assert!(listing.sites.is_empty());
    let record = listing.record.unwrap();
    assert_eq!(record.domain, "example.test");
    assert!(record.shares_cookies());
    let about: Vec<&str> = record
        .cookies
        .iter()
        .map(|held| held.about.as_str())
        .collect();
    assert_eq!(
        about,
        [
            "session · all of example.test · under /account · until 1 January 2027 · Secure · \
            HttpOnly · SameSite=Strict",
            "theme · www.example.test · no end date",
        ]
    );
    assert!(!format!("{record:?}").contains("secret"));
}

#[test]
fn a_record_offers_the_usual_permissions_and_any_other_that_was_answered() {
    let answer = |origin: &str, permission, state| (origin.to_owned(), permission, state);
    let midi = PermissionDescriptor::Midi { sysex: false };
    let camera = PermissionDescriptor::Camera;
    let kept = Kept {
        shown: Some(SITE.into()),
        permissions: vec![
            answer(SITE, camera.clone(), PermissionState::Denied),
            answer(SITE, midi.clone(), PermissionState::Granted),
            answer(
                "https://other.test",
                PermissionDescriptor::Microphone,
                PermissionState::Granted,
            ),
        ],
        ..Default::default()
    };
    let permissions = listed(&kept, Vec::new()).record.unwrap().permissions;
    assert_eq!(permissions.len(), ASKED_FOR.len() + 1);
    let state = |wanted: &PermissionDescriptor| {
        let mut held = permissions.iter().filter(|(held, _)| held == wanted);
        (held.next().unwrap().1, held.count())
    };
    assert_eq!(state(&camera), (PermissionState::Denied, 0));
    assert_eq!(state(&midi), (PermissionState::Granted, 0));
    assert_eq!(
        state(&PermissionDescriptor::Microphone),
        (PermissionState::Prompt, 0)
    );
}

#[test]
fn engines_with_their_own_cookies_are_named_when_they_cannot_be_read() {
    let engine = inker::routing::ENGINE_WELD_CHROMIUM;
    let held = Cookie {
        engine: Some(engine.into()),
        id: cookie("sid", "example.test").id(),
        about: "sid".into(),
    };
    let record = |answer: Answer| {
        let kept = Kept {
            shown: Some(SITE.into()),
            hosted: vec![(engine.into(), answer)],
            ..Default::default()
        };
        listed(&kept, vec![cookie("own", "example.test")])
            .record
            .unwrap()
    };
    for answer in [
        Answer::Closed,
        Answer::Asked,
        Answer::Refused("not wired".into()),
        Answer::Cookies(Vec::new()),
    ] {
        let record = record(answer);
        assert_eq!((record.cookies.len(), record.elsewhere.len()), (1, 1));
        assert!(record.elsewhere[0].contains(&engine_label(engine)));
    }
    let record = record(Answer::Cookies(vec![held.clone()]));
    assert_eq!(record.cookies.last(), Some(&held));
    assert!(record.elsewhere.is_empty());
}

#[test]
fn a_typed_address_becomes_a_site_and_a_word_stays_a_search() {
    let origin = |typed: &str| typed_origin(typed);
    assert_eq!(
        origin("example.test").as_deref(),
        Some("https://example.test")
    );
    assert_eq!(
        origin("http://example.test:80/a").as_deref(),
        Some("http://example.test")
    );
    assert_eq!(
        origin("localhost:8080").as_deref(),
        Some("https://localhost:8080")
    );
    for other in ["", "exam", "two words.test", "gemini://example.test"] {
        assert_eq!(origin(other), None, "{other}");
    }
}

#[test]
fn addresses_without_a_domain_stand_for_themselves() {
    assert_eq!(domain_of("https://192.0.2.7:8443"), "192.0.2.7");
    assert_eq!(domain_of("http://localhost:3000"), "localhost");
}
