#![cfg(feature = "gemini")]

use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use document_session_api::{
    Coverage, DocumentA11yAction, DocumentA11yActionRequest, DocumentA11yRole, Inspection,
    InspectionField, SessionButtonState, SessionFocusDirection, SessionInput, SessionKey,
    SessionPointerButton, SessionScrollKey,
};
use gemini_protocol::server::{Reply, Request, ServerConfig, acceptor, serve};
use inker::webcue::{
    self, Command, Event, Reply as Answer, RequestId, SemanticAction, SemanticPayload, Surface,
};
use inker::{SessionNavigationCommand as Nav, routing::ReaderAvailability};
use pelt::gemini::{Browser, Decision, DocumentHost, Failure};
use tokio::runtime::Runtime;

struct Capsule {
    port: u16,
    requests: Arc<Mutex<Vec<String>>>,
    server: tokio::task::JoinHandle<std::io::Result<()>>,
}

impl Capsule {
    fn start(runtime: &Runtime, port: u16, https: &str) -> Self {
        let key = rcgen::KeyPair::generate().unwrap();
        let cert = rcgen::CertificateParams::new(vec!["localhost".into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let tls = acceptor(
            vec![cert.der().to_vec().into()],
            key.serialize_der().try_into().unwrap(),
        )
        .unwrap();
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind(("127.0.0.1", port)))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        let target = https.to_string();
        let server = runtime.spawn(serve(
            listener,
            tls,
            move |req: Request| {
                log.lock().unwrap().push(req.path().to_owned());
                let target = target.clone();
                async move {
                    match req.path() {
                        "/" => Reply::gemtext(format!(
                            "# Start\n=> /next Continue\n=> {target} Web\n=> /notes Markdown\n{}",
                            "Line\n\n".repeat(40)
                        )),
                        "/next" => Reply::gemtext("# Second\n## Notes\n## Notes\n=> / Home\n"),
                        "/notes" => {
                            Reply::success("text/markdown; charset=utf-8", "# Notes\n\n[Home](/)\n")
                        },
                        "/redirect" => Reply::redirect(target),
                        "/slow" => {
                            tokio::time::sleep(Duration::from_millis(350)).await;
                            Reply::gemtext("# Late\n")
                        },
                        _ => Reply::not_found("unknown"),
                    }
                }
            },
            ServerConfig::default(),
            std::future::pending(),
        ));
        Self {
            port,
            requests,
            server,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("gemini://localhost:{}{path}", self.port)
    }

    fn count(&self, path: &str) -> usize {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|s| *s == path)
            .count()
    }
}

fn settle(browser: &mut Browser) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while browser.pending() {
        assert!(Instant::now() < deadline, "{}", browser.status());
        browser.poll();
        std::thread::sleep(Duration::from_millis(3));
    }
    eprintln!("{:?}", browser.observation());
    drop(browser.frame(900, 560));
    browser.presented();
}

fn inspect(browser: &mut Browser, id: u64) -> Vec<String> {
    let ctrl = browser.controller_mut().unwrap();
    let revision = ctrl.session().content_revision().unwrap();
    let direct = ctrl
        .session()
        .inspect_field(InspectionField::Headings, revision)
        .unwrap();
    let surface = ctrl.cue_surface_mut();
    let key = surface
        .request(RequestId(id), Command::Inspect(InspectionField::Headings))
        .unwrap();
    surface.advance(Duration::ZERO).unwrap();
    let mut replies = Vec::new();
    while let Some(env) = surface.poll_event() {
        if let Event::Completed { request, result } = env.event {
            assert_eq!(request, key);
            let Answer::Inspection(value) = result.unwrap() else {
                panic!("expected headings")
            };
            replies.push(value);
        }
    }
    assert_eq!(replies, [direct]);
    let Inspection::Headings {
        coverage: Coverage::Complete(headings),
        ..
    } = replies.pop().unwrap()
    else {
        panic!("incomplete")
    };
    headings.into_iter().map(|h| h.text).collect()
}

fn publication(browser: &mut Browser) -> Vec<SemanticAction> {
    let surface = browser.controller_mut().unwrap().cue_surface_mut();
    surface
        .request(RequestId(10), Command::SetSemantics(true))
        .unwrap();
    surface.advance(Duration::ZERO).unwrap();
    let mut clicks = vec![];
    let mut names = vec![];
    while let Some(env) = surface.poll_event() {
        if let Event::Semantics {
            publication,
            payload: SemanticPayload::Snapshot(tree),
        } = env.event
        {
            for node in tree
                .nodes()
                .iter()
                .filter(|n| n.role == DocumentA11yRole::Link)
            {
                names.push(node.name.as_deref().unwrap().to_owned());
                clicks.push(SemanticAction::Document {
                    publication,
                    action: DocumentA11yActionRequest {
                        revision: tree.revision(),
                        target: node.id,
                        action: DocumentA11yAction::Click,
                        data: None,
                    },
                });
            }
        }
    }
    assert_eq!(names, ["Continue", "Web", "Markdown"]);
    clicks
}

fn pointer(browser: &mut Browser, link: usize) {
    let ctrl = browser.controller().unwrap();
    let tree = ctrl.accessibility_projection().unwrap();
    let n = tree
        .nodes()
        .iter()
        .filter(|node| node.role == DocumentA11yRole::Link)
        .nth(link)
        .unwrap();
    let p = ctrl
        .session()
        .resolve_click(tree.revision(), n.id)
        .unwrap()
        .point;
    for state in [SessionButtonState::Pressed, SessionButtonState::Released] {
        browser.input(SessionInput::PointerButton {
            x: p.x,
            y: p.y,
            button: SessionPointerButton::Primary,
            state,
            modifiers: Default::default(),
        });
    }
    settle(browser);
}

#[test]
fn three_links() {
    let runtime = Runtime::new().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let capsule = Capsule::start(
        &runtime,
        0,
        &format!("https://{}/", listener.local_addr().unwrap()),
    );
    let dir = tempfile::tempdir().unwrap();
    let mut browser = Browser::new(capsule.url("/"), dir.path().join("pins"));
    settle(&mut browser);
    assert!(browser.ready(), "{}", browser.status());
    assert_eq!(capsule.count("/"), 1);
    assert_eq!(browser.controller().unwrap().links().len(), 3);
    let actions = publication(&mut browser);
    assert_eq!(inspect(&mut browser, 11), ["Start"]);
    let source = browser.controller().unwrap().session_identity();
    browser.activate(actions[1].clone()).unwrap();
    settle(&mut browser);
    assert!(matches!(
        browser.decision(),
        Decision::Transport(Failure::MissingTransport)
    ));
    assert!(browser.observation().origin.is_some());
    assert!(browser.observation().route.is_none());
    assert_eq!(browser.controller().unwrap().session_identity(), source);
    assert_eq!(inspect(&mut browser, 12), ["Start"]);
    assert!(matches!(
        browser.activate(actions[1].clone()),
        Err(webcue::Error::Stale)
    ));
    pointer(&mut browser, 2);
    assert_eq!(capsule.count("/notes"), 1);
    assert!(
        browser
            .observation()
            .media_type
            .as_deref()
            .unwrap()
            .starts_with("text/markdown")
    );
    if cfg!(feature = "markdown") {
        assert_eq!(
            browser.controller().unwrap().engine_id(),
            "nematic.markdown"
        );
        assert_eq!(browser.controller().unwrap().links()[0].url, "/");
        browser.navigation(Nav::Back);
        settle(&mut browser);
        browser.toggle_markdown();
        pointer(&mut browser, 2);
    }
    assert_eq!(browser.decision(), &Decision::NoReader);
    let skip = &browser.observation().route.as_ref().unwrap().skipped[0];
    assert_eq!(skip.engine_id, "nematic.markdown");
    assert_eq!(
        skip.reason,
        if cfg!(feature = "markdown") {
            ReaderAvailability::Disabled
        } else {
            ReaderAvailability::Absent
        }
    );
    assert_eq!(browser.controller().unwrap().address(), capsule.url("/"));
    let count = capsule.count("/notes");
    if cfg!(feature = "markdown") {
        browser.toggle_markdown();
        settle(&mut browser);
        assert_eq!(
            browser.controller().unwrap().engine_id(),
            "nematic.markdown"
        );
        assert_eq!(capsule.count("/notes"), count);
        assert!(
            browser.controller().unwrap().can_go_back(),
            "re-enabling a reader must preserve the source history entry"
        );
        let visits = capsule.count("/");
        pointer(&mut browser, 0);
        assert_eq!(browser.controller().unwrap().address(), capsule.url("/"));
        assert_eq!(capsule.count("/"), visits + 1);
    } else {
        assert_eq!(browser.controller().unwrap().session_identity(), source);
        assert!(!browser.controller().unwrap().can_go_back());
    }
    assert!(browser.scroll_for_key(SessionScrollKey::PageDown));
    assert!(browser.scroll_for_key(SessionScrollKey::Home));
    browser.navigation(Nav::Address(capsule.url("/redirect")));
    settle(&mut browser);
    assert!(matches!(
        browser.decision(),
        Decision::Transport(Failure::MissingTransport)
    ));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(capsule.count("/redirect"), 1);
    assert_eq!(browser.observation().hops.len(), 2);
    browser.input(SessionInput::FocusMove(SessionFocusDirection::Forward));
    browser.input(SessionInput::Key {
        key: SessionKey::Enter,
        state: SessionButtonState::Pressed,
        repeat: false,
        modifiers: Default::default(),
    });
    settle(&mut browser);
    assert_eq!(capsule.count("/next"), 1, "{}", browser.status());
    assert_eq!(inspect(&mut browser, 13), ["Second", "Notes", "Notes"]);
    assert!(matches!(
        browser.activate(actions[0].clone()),
        Err(webcue::Error::Stale)
    ));
    browser.navigation(Nav::Back);
    settle(&mut browser);
    assert_eq!(browser.controller().unwrap().address(), capsule.url("/"));
    browser.navigation(Nav::Forward);
    settle(&mut browser);
    browser.navigation(Nav::Reload);
    settle(&mut browser);
    assert_eq!(capsule.count("/next"), 3);
    browser.navigation(Nav::Address(capsule.url("/slow")));
    browser.navigation(Nav::Stop);
    assert_eq!(browser.decision(), &Decision::Stopped);
    assert_eq!(
        browser.controller().unwrap().address(),
        capsule.url("/next")
    );
}

#[test]
fn cue_activation_has_one_host_decision_and_no_completion() {
    let runtime = Runtime::new().unwrap();
    let capsule = Capsule::start(&runtime, 0, "https://localhost/");
    let dir = tempfile::tempdir().unwrap();
    let mut seen = std::collections::HashSet::new();
    for link in [1, 2, 0, 0] {
        let mut browser = Browser::new(capsule.url("/"), dir.path().join("pins"));
        settle(&mut browser);
        let source = browser.controller().unwrap().session_identity();
        let action = publication(&mut browser)[link].clone();
        assert_eq!(inspect(&mut browser, 11), ["Start"]);
        let before = capsule.requests.lock().unwrap().len();
        let events = browser.activate(action.clone()).unwrap();
        let nav = browser.observation();
        let request = nav.request;
        assert!(events.windows(2).all(|e| e[0].sequence < e[1].sequence));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e.event, Event::DocumentInput(_)))
                .count(),
            2
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e.event, Event::Completed { .. }))
        );
        let destinations: Vec<_> = events
            .iter()
            .filter_map(|e| match &e.event {
                Event::NavigationRequested { address } => Some(((e.scope, e.sequence), address)),
                _ => None,
            })
            .collect();
        // Cue reports the authored target. The host resolves it against the source.
        let target = ["/next", "https://localhost/", "/notes"][link];
        assert_eq!(destinations, [(nav.origin.unwrap(), &target.to_owned())]);
        assert_eq!(
            nav.address,
            if link == 1 {
                target.to_owned()
            } else {
                capsule.url(target)
            }
        );
        assert!(seen.insert(nav.origin.unwrap()));
        settle(&mut browser);
        let nav = browser.observation();
        assert_eq!(nav.request, request);
        assert_eq!(nav.hops.len(), 1);
        assert_eq!(
            capsule.requests.lock().unwrap().len(),
            before + usize::from(link != 1)
        );
        assert_eq!(nav.success_code, (link != 1).then_some(20));
        match link {
            1 => {
                assert_eq!(nav.hops[0].admission, Err(Failure::MissingTransport));
                assert_eq!(nav.decision, Decision::Transport(Failure::MissingTransport));
            },
            2 if !cfg!(feature = "markdown") => assert_eq!(nav.decision, Decision::NoReader),
            _ => {
                let selected = &nav
                    .route
                    .as_ref()
                    .unwrap()
                    .selected
                    .as_ref()
                    .unwrap()
                    .engine_id;
                assert_eq!(
                    nav.decision,
                    Decision::Opened {
                        engine: selected.clone()
                    }
                );
                assert_ne!(browser.controller().unwrap().session_identity(), source);
            },
        }
        if !browser.ready() {
            assert_eq!(browser.controller().unwrap().session_identity(), source);
            assert_eq!(inspect(&mut browser, 12), ["Start"]);
        }
        assert!(matches!(
            browser.activate(action),
            Err(webcue::Error::Stale)
        ));
        assert_eq!(browser.observation().request, request);
    }
}

#[test]
fn a_changed_certificate_needs_a_new_decision() {
    let runtime = Runtime::new().unwrap();
    let capsule = Capsule::start(&runtime, 0, "https://localhost/");
    let dir = tempfile::tempdir().unwrap();
    let pins = dir.path().join("pins");
    let mut browser = Browser::new(capsule.url("/"), pins.clone());
    settle(&mut browser);
    let first = std::fs::read(&pins).unwrap();
    browser.navigation(Nav::Reload);
    settle(&mut browser);
    assert_eq!(capsule.count("/"), 2);
    let port = capsule.port;
    capsule.server.abort();
    let _ = runtime.block_on(capsule.server);
    let changed = Capsule::start(&runtime, port, "https://localhost/");
    browser.navigation(Nav::Reload);
    settle(&mut browser);
    assert!(browser.trust_pending(), "{}", browser.status());
    assert_eq!(changed.count("/"), 0);
    browser.decide_trust(false);
    assert_eq!(std::fs::read(&pins).unwrap(), first);
    assert_eq!(browser.decision(), &Decision::RejectedCertificate);
    browser.navigation(Nav::Reload);
    settle(&mut browser);
    assert!(browser.trust_pending());
    browser.decide_trust(true);
    settle(&mut browser);
    assert!(browser.ready(), "{}", browser.status());
    assert_ne!(std::fs::read(&pins).unwrap(), first);
    assert_eq!(changed.count("/"), 1);
}

#[test]
fn late_response_cannot_commit_after_stop_or_replacement() {
    let runtime = Runtime::new().unwrap();
    let capsule = Capsule::start(&runtime, 0, "https://localhost/");
    let dir = tempfile::tempdir().unwrap();
    let mut browser = Browser::new(capsule.url("/"), dir.path().join("pins"));
    settle(&mut browser);
    let identity = browser.controller().unwrap().session_identity();
    for iteration in 1..=2 {
        browser.navigation(Nav::Address(capsule.url("/slow")));
        let deadline = Instant::now() + Duration::from_secs(5);
        while capsule.count("/slow") < iteration {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        // Leave the completed reply in the mailbox until the load has changed.
        std::thread::sleep(Duration::from_millis(450));
        if iteration == 1 {
            browser.navigation(Nav::Stop);
            assert!(!browser.poll());
            assert_eq!(browser.controller().unwrap().session_identity(), identity);
        } else {
            browser.navigation(Nav::Address(capsule.url("/next")));
            settle(&mut browser);
            assert_eq!(
                browser.controller().unwrap().address(),
                capsule.url("/next")
            );
        }
    }
    browser.navigation(Nav::Back);
    settle(&mut browser);
    assert_eq!(browser.controller().unwrap().address(), capsule.url("/"));
}

#[test]
#[ignore = "requires a desktop session and GPU"]
fn native_window_presents_capsule() {
    let runtime = Runtime::new().unwrap();
    let capsule = Capsule::start(&runtime, 0, "https://localhost/");
    let dir = tempfile::tempdir().unwrap();
    let mut child = std::process::Command::new(
        std::env::var_os("PELT_TEST_BINARY").unwrap_or_else(|| env!("CARGO_BIN_EXE_pelt").into()),
    )
    .arg("--pins")
    .arg(dir.path().join("pins"))
    .args(["--frames", "2"])
    .arg(capsule.url("/"))
    .spawn()
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "{status}");
            break;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("window did not present the requested frames");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(capsule.count("/"), 1);
}
