use graphshell_host::mere_host::{MereHost, SelectedPersonaRef, fixture_handlers};
use muniment::MemoryBackend;
use page_load::wire::{AnswerHead, WIRE_VERSION};

use super::*;

const PERSONA: &str = "graphshell://local-scope/test";
const PAGE: &str = "gemini://capsule.example/notes";
const TEXT: &[u8] = b"```\n# not this\n```\n# Compost\n=> bins The bins\r\nCaf\xc3\xa9\n";

fn services() -> Services {
    Services::parse(
        r#"
        [[gateways]]
        name = "One"
        operator = "First operator"
        endpoint = "https://one.example/"
        [[gateways]]
        name = "Two"
        operator = "Second operator"
        endpoint = "https://two.example/gateway"
        [[searches]]
        name = "Find"
        operator = "Third operator"
        address = "gemini://find.example/search"
        "#,
    )
    .unwrap()
}

fn answer(outcome: Outcome, body: &[u8]) -> Reply {
    let answer = Answer {
        head: AnswerHead {
            version: WIRE_VERSION,
            requested_url: PAGE.into(),
            final_url: format!("{PAGE}/"),
            redirects: vec![format!("{PAGE}/")],
            gateway_saw_certificate: Some("ab".repeat(32)),
            outcome,
        },
        body: body.to_vec(),
    };
    Reply::Bytes {
        status: 200,
        bytes: answer.encode(&WireLimits::default()).unwrap(),
    }
}

fn document(media_type: &str) -> Outcome {
    Outcome::Document {
        media_type: media_type.into(),
        status: Some(20),
    }
}

fn read(media_type: &str, body: &[u8]) -> GatewayRead {
    let mut plan = ReadPlan::new(PAGE, &services(), None).unwrap();
    plan.start();
    match plan.receive(answer(document(media_type), body)) {
        Step::Read(read) => *read,
        other => panic!("{other:?}"),
    }
}

fn host() -> (MereHost<MemoryBackend>, MemoryBackend) {
    let store = MemoryBackend::new();
    let persona = SelectedPersonaRef {
        persona: PERSONA.into(),
        profile: "profile:smolweb".into(),
    };
    let host = MereHost::fixture(store.clone(), persona, fixture_handlers()).unwrap();
    (host, store)
}

#[test]
fn services_must_be_safe_addresses_and_survive_editing() {
    let services = services();
    assert_eq!(
        Services::parse(&services.to_text().unwrap()).unwrap(),
        services
    );
    let urls: Vec<_> = services
        .gateways
        .iter()
        .map(|gateway| gateway.read_url().unwrap())
        .collect();
    assert_eq!(
        urls,
        [
            "https://one.example/v1/read",
            "https://two.example/gateway/v1/read"
        ]
    );
    for endpoint in [
        "http://one.example/",
        "https://user:pass@one.example/",
        "https://one.example/?key=1",
        "ftp://one.example/",
    ] {
        let text = format!("[[gateways]]\nname='x'\noperator='x'\nendpoint='{endpoint}'");
        assert!(Services::parse(&text).is_err(), "{endpoint}");
    }
    let own = "[[gateways]]\nname='x'\noperator='x'\nendpoint='http://127.0.0.1:8965'";
    assert!(Services::parse(own).is_ok(), "a gateway on this device");
    assert_eq!(
        services.searches[0]
            .address_for("caf\u{e9} & bins")
            .unwrap(),
        "gemini://find.example/search?caf%C3%A9%20%26%20bins"
    );
}

#[test]
fn a_lost_gateway_is_passed_over_and_the_last_good_one_is_asked_first() {
    let services = services();
    let mut plan = ReadPlan::new(&format!("{PAGE}#part"), &services, None).unwrap();
    assert_eq!(plan.start(), Step::Ask(services.gateways[0].clone()));
    assert_eq!(
        plan.receive(Reply::Unreachable("no connection".into())),
        Step::Ask(services.gateways[1].clone())
    );
    let Step::Read(read) = plan.receive(answer(document("text/gemini"), TEXT)) else {
        panic!("the second gateway answers");
    };
    assert_eq!(read.gateway, services.gateways[1]);
    assert_eq!(read.skipped[0].gateway, "One");
    let last = Some(services.gateways[1].endpoint.as_str());
    let mut plan = ReadPlan::new(PAGE, &services, last).unwrap();
    assert_eq!(plan.start(), Step::Ask(services.gateways[1].clone()));
}

#[test]
fn this_computer_reads_first_when_listed_first_and_says_no_gateway_was_used() {
    let mut services = services();
    let own = Gateway {
        name: "This computer".into(),
        operator: "you".into(),
        endpoint: THIS_DEVICE.into(),
    };
    services.gateways.insert(0, own);
    let services = Services::parse(&services.to_text().unwrap()).unwrap();
    let mut plan = ReadPlan::new(PAGE, &services, Some("https://two.example/gateway")).unwrap();
    let Step::Ask(first) = plan.start() else {
        panic!("a reader to ask");
    };
    assert!(first.is_this_device());
    let Step::Read(read) = plan.receive(answer(document("text/gemini"), TEXT)) else {
        panic!("this computer read it");
    };
    let route = ReadRoute::new(&read, 1).unwrap();
    assert!(route.this_device);
    let lines = route.lines().join("\n");
    assert!(
        lines.contains("straight from the site") && !lines.contains("ateway"),
        "{lines}"
    );

    let mut plan = ReadPlan::new(PAGE, &services, Some("https://two.example/gateway")).unwrap();
    plan.start();
    assert_eq!(
        plan.receive(Reply::Unreachable("not running".into())),
        Step::Ask(services.gateways[2].clone())
    );
}

#[test]
fn a_friends_computer_is_named_by_the_permission_it_gave() {
    let listed = |id: &str| {
        let gateway = Gateway {
            name: "Bea's desktop".into(),
            operator: "a friend".into(),
            endpoint: format!("friend:{id}"),
        };
        let services = Services {
            gateways: vec![gateway],
            ..Services::default()
        };
        Services::parse(&services.to_text().unwrap())
    };
    let id = "ab".repeat(32);
    let gateway = listed(&id).unwrap().gateways.remove(0);
    assert_eq!(gateway.friend(), Some(id.as_str()));
    assert!(!gateway.is_this_device());
    assert!(listed("ab").is_err());
    assert!(listed(&"zz".repeat(32)).is_err());
}

#[test]
fn only_gateway_faults_move_on_to_another_gateway() {
    let busy = Outcome::GatewayRefused {
        reason: RefusalReason::Busy,
        message: "busy".into(),
    };
    for reply in [
        answer(busy, b""),
        answer(
            Outcome::GatewayFailed {
                message: "x".into(),
            },
            b"",
        ),
        Reply::Bytes {
            status: 503,
            bytes: Vec::new(),
        },
        Reply::Bytes {
            status: 200,
            bytes: b"<html>".to_vec(),
        },
    ] {
        let mut plan = ReadPlan::new(PAGE, &services(), None).unwrap();
        plan.start();
        assert!(matches!(plan.receive(reply), Step::Ask(gateway) if gateway.name == "Two"));
    }
    for outcome in [
        Outcome::OriginFailed {
            message: "gone".into(),
            status: Some(52),
        },
        Outcome::InputRequired {
            prompt: "Name".into(),
            sensitive: false,
            status: Some(10),
        },
        Outcome::CertificateRequired {
            prompt: String::new(),
            status: Some(60),
        },
        Outcome::CertificateChanged {
            target: "a".into(),
            pinned: "b".into(),
            seen: "c".into(),
        },
        Outcome::GatewayRefused {
            reason: RefusalReason::PrivateNetwork,
            message: "private".into(),
        },
    ] {
        let mut plan = ReadPlan::new(PAGE, &services(), None).unwrap();
        plan.start();
        assert!(matches!(plan.receive(answer(outcome, b"")), Step::Read(_)));
    }
    let mut plan = ReadPlan::new(PAGE, &Services::default(), None).unwrap();
    assert_eq!(plan.start(), Step::NoGateway(Vec::new()));
    assert!(ReadPlan::new("https://capsule.example/", &services(), None).is_err());
}

#[test]
fn a_page_keeps_its_original_bytes_and_joins_the_page_that_led_to_it() {
    pollster::block_on(async {
        let (mut host, store) = host();
        let from = crate::product::ProductHost::create_address(
            &mut host,
            "gemini://capsule.example/",
            "Home",
        )
        .unwrap();
        let read = read("text/gemini; lang=en", TEXT);
        let member = keep_read(&mut host, &store, &read, Some(from), PERSONA, 5_000)
            .await
            .unwrap();
        let (_, node) = host.graph().get_node_by_id(member).unwrap();
        assert_eq!(node.url(), format!("{PAGE}/"));
        assert_eq!(node.title, "Compost");
        assert_eq!(node.media_type.as_deref(), Some("text/gemini"));
        assert!(node.body.as_deref().unwrap().contains("Caf\u{e9}"));
        let kept = load_read(&store, &format!("{PAGE}/#part"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(kept.original().unwrap(), TEXT);
        assert_eq!(
            (kept.route.status, kept.route.requested_url.as_str()),
            (Some(20), PAGE)
        );
        assert_eq!(read_route(host.graph(), member), Some(kept.route));
        let again = keep_read(&mut host, &store, &read, Some(from), PERSONA, 6_000)
            .await
            .unwrap();
        assert_eq!(again, member, "reading again refreshes the same object");

        assert!(
            forget_read(&mut host, &store, &format!("{PAGE}/"), true, PERSONA, 7)
                .await
                .unwrap()
        );
        assert!(host.graph().get_node_by_id(member).is_none());
        assert!(host.graph().get_node_by_id(from).is_some());
        assert!(
            load_read(&store, &format!("{PAGE}/"))
                .await
                .unwrap()
                .is_none()
        );
    });
}

#[test]
fn a_page_the_person_worked_on_keeps_its_object_and_loses_its_text() {
    pollster::block_on(async {
        let (mut host, store) = host();
        let read = read("text/gemini", TEXT);
        let member = keep_read(&mut host, &store, &read, None, PERSONA, 5_000)
            .await
            .unwrap();
        let key = host.graph().get_node_key_by_id(member).unwrap();
        host.set_facet(key, "person.note/v1", serde_json::json!("mine"))
            .unwrap();
        forget_read(&mut host, &store, &format!("{PAGE}/"), true, PERSONA, 7)
            .await
            .unwrap();
        let (_, node) = host.graph().get_node_by_id(member).unwrap();
        assert!(node.body.is_none());
        assert_eq!(read_route(host.graph(), member), None);
    });
}

#[test]
fn what_cannot_be_shown_is_refused_before_anything_is_saved() {
    pollster::block_on(async {
        let (mut host, store) = host();
        let nodes = host.graph().nodes().count();
        for media_type in ["image/png", "text/gemini; charset=shift_jis", "text/html"] {
            let read = read(media_type, b"x");
            let kept = keep_read(&mut host, &store, &read, None, PERSONA, 5_000).await;
            assert!(kept.is_err() && readable(&read).is_err(), "{media_type}");
        }
        assert_eq!(host.graph().nodes().count(), nodes);
        assert!(
            load_read(&store, &format!("{PAGE}/"))
                .await
                .unwrap()
                .is_none()
        );
    });
}

#[test]
fn a_kept_page_opens_in_the_reader_with_whole_links() {
    let page = "# Moss\n\n=> ferns About ferns\n=> /ask Ask\n=> https://example.com/ Web\n";
    let shown = shown_document(
        "gemini://garden.example/notes/moss",
        "Moss",
        page.as_bytes(),
    )
    .unwrap();
    let document: inker::EngineDocument = serde_json::from_str(&shown).unwrap();
    assert_eq!(document.address, "gemini://garden.example/notes/moss");
    assert_eq!(
        document.provenance.source_kind.as_deref(),
        Some(pelt_core::native::DOCUMENT_ENGINE_ID)
    );
    for link in [
        "gemini://garden.example/notes/ferns",
        "gemini://garden.example/ask",
        "https://example.com/",
    ] {
        assert!(shown.contains(&format!("\"{link}\"")), "{link}: {shown}");
    }
    assert!(shown_document("gemini://garden.example/", "", &[0xff]).is_err());
}

#[test]
fn gopher_menus_and_text_are_kept_and_shown_with_links() {
    pollster::block_on(async {
        let (mut host, store) = host();
        let mut open = async |address: &str, media_type: &str, bytes: &[u8]| {
            let mut read = read(media_type, bytes);
            read.answer.head.requested_url = address.into();
            read.answer.head.final_url = address.into();
            let id = keep_read(&mut host, &store, &read, None, PERSONA, 5_000)
                .await
                .unwrap();
            let (_, node) = host.graph().get_node_by_id(id).unwrap();
            (node.media_type.clone().unwrap(), node.body.clone().unwrap())
        };
        assert!(reads("gopher://garden.example/") && !reads("gopher:"));
        let menu = b"iHello\t\t\t70\r\n0My notes\t/my notes\tgarden.example\t70\r\n\
            7Find\t/find\tgarden.example\t70\r\n.\r\n";
        let address = "gopher://garden.example/1/";
        let (mime, body) = open(address, "application/gopher-menu", menu).await;
        assert_eq!(mime, "application/gopher-menu");
        let shown = shown_menu(address, "Garden", body.as_bytes()).unwrap();
        for link in [
            "gopher://garden.example/0/my notes",
            "gopher://garden.example/7/find",
        ] {
            assert!(shown.contains(&format!("\"target\":\"{link}\"")), "{shown}");
        }
        assert!(shown.contains("Hello"));

        let address = "gopher://garden.example/0/notes";
        let (_, body) = open(address, "text/plain", b"Caf\xe9\r\n.\r\n").await;
        assert_eq!(body, "Caf\u{e9}\r\n");
    });
}

#[test]
fn micron_pages_are_kept_and_shown_with_links_to_their_node() {
    const NODE: &str = "7fc8950ec4e50695be76eddc8e539ee8";
    let address = format!("{NODE}:/page/index.mu");
    assert!(reads(&address) && !reads(NODE) && !reads(&format!("{NODE}:page")));
    let mut plan = ReadPlan::new(&format!("{address}#top"), &services(), None).unwrap();
    assert!(matches!(plan.start(), Step::Ask(_)));
    assert_eq!(ReadRequest::decode(&plan.body()).unwrap().url, address);

    let page = b">Moss garden\n`[The bins`:/page/bins.mu]\nName `<name`>\n";
    pollster::block_on(async {
        let (mut host, store) = host();
        let mut read = read("text/micron; charset=utf-8", page);
        read.answer.head.requested_url = address.clone();
        read.answer.head.final_url = address.clone();
        read.answer.head.gateway_saw_certificate = None;
        let id = keep_read(&mut host, &store, &read, None, PERSONA, 5_000)
            .await
            .unwrap();
        let (_, node) = host.graph().get_node_by_id(id).unwrap();
        assert_eq!(node.url(), address);
        assert_eq!(node.title, "Moss garden");
        assert_eq!(node.media_type.as_deref(), Some("text/micron"));
        let kept = load_read(&store, &address).await.unwrap().unwrap();
        assert_eq!(kept.original().unwrap(), page);
        let lines = kept.route.lines().join(" ");
        assert!(lines.contains("Reticulum encrypted"), "{lines}");

        let shown = shown_micron(&address, "", node.body.as_ref().unwrap().as_bytes()).unwrap();
        assert!(
            shown.contains(&format!("\"{NODE}:/page/bins.mu\"")),
            "{shown}"
        );
        assert!(!shown.contains("Submit"), "{shown}");
    });
}
