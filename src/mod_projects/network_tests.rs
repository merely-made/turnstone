// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A granted mod on the network, over a wire the test holds: which sites it reaches,
//! what a request carries, and what the window can do while a site is slow. `net.wasm`
//! is document-host's own fixture guest; its `fetch` turn writes the answer into the
//! document's first text node.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use genet_documents::LocalFetcher;
use inker::session_engine::{DocumentSession, SessionEngine, SessionSpawnRequest};
use mere_document_lanes::ResourceFetchPolicy;
use netrender::Scene;

const MOD: &str = "notes-mod";
const SITES: &str = "\"allowed.test\", \"*.wild.test\"";

/// A wire that records each request and answers by path.
#[derive(Default)]
struct Wire {
    seen: Mutex<Vec<netfetcher::WireRequest>>,
    /// Requests whose answer was given up on before it came.
    dropped: Arc<AtomicUsize>,
}

struct Given(Arc<AtomicUsize>, bool);
impl Drop for Given {
    fn drop(&mut self) {
        if !self.1 {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Wire {
    fn urls(&self) -> Vec<String> {
        lock(&self.seen).iter().map(|r| r.url.to_string()).collect()
    }
}

impl netfetcher::Transport for Wire {
    fn send(&self, request: netfetcher::WireRequest) -> netfetcher::TransportFuture<'_> {
        let path = request.url.path().to_string();
        lock(&self.seen).push(request);
        let given = Given(self.dropped.clone(), false);
        Box::pin(async move {
            let mut given = given;
            let redirect = |to: &str| (302, vec![("location".into(), to.into())], String::new());
            let (status, mut headers, body) = match path.as_str() {
                "/away" => redirect("https://elsewhere.test/secret"),
                "/near" => redirect("https://sub.wild.test/plain"),
                "/large" => (200, Vec::new(), "x".repeat(4096)),
                "/missing" => (404, Vec::new(), "nothing here".into()),
                "/slow" => {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    (200, Vec::new(), "late".into())
                },
                _ => (200, Vec::new(), format!("body of {path}")),
            };
            headers.push(("content-type".into(), "text/plain".into()));
            headers.push(("set-cookie".into(), "id=1; Path=/".into()));
            given.1 = true;
            Some(netfetcher::RawResponse::once(status, headers, body.into()))
        })
    }
}

fn manifest(dir: &Path, sites: &str) {
    let text = format!(
        "mod_id = \"{MOD}\"\ncapabilities = [\"network\"]\ndocument_script_origins = [{sites}]\n"
    );
    std::fs::write(dir.join(PROJECTS_DIR).join(MOD).join("mod.toml"), text).unwrap();
}

/// The net fixture, granted and attached to its document over `wire`.
fn granted(wire: &Arc<Wire>, limits: ResourceFetchPolicy) -> (Arc<ModProjectHost>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let host = Arc::new(ModProjectHost::open(dir.path()));
    host.set_network(ModNetwork::new(wire.clone(), limits));
    installed(&host, dir.path());
    host.attach(MOD).unwrap();
    (host, dir)
}

fn installed(host: &ModProjectHost, dir: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mod-projects");
    host.create(None).unwrap();
    std::fs::copy(
        fixtures.join("alt/net.wasm"),
        dir.join(PROJECTS_DIR).join(MOD).join("component.wasm"),
    )
    .unwrap();
    manifest(dir, SITES);
    // The manifest is read at a reload, which the missing grant then refuses.
    host.reload(MOD).unwrap_err();
    host.set_grant(MOD, "network", true).unwrap();
    host.reload(MOD).unwrap();
}

fn limits() -> ResourceFetchPolicy {
    ResourceFetchPolicy::default()
}

fn text(host: &ModProjectHost) -> String {
    host.listing().rows[0].document[2].trim().to_string()
}

#[test]
fn a_granted_mod_fetches_from_a_site_its_manifest_names_without_credentials() {
    let wire = Arc::new(Wire::default());
    let (host, _dir) = granted(&wire, limits());
    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/plain").unwrap();
    assert_eq!(line, "turn fetch: applied, rev 1");
    assert_eq!(text(&host), "#text \"body of /plain\"");
    // The answer set a cookie. The next request to the same site does not carry it.
    host.turn_blocking(MOD, "fetch", "https://deep.wild.test/again").unwrap();
    host.turn_blocking(MOD, "fetch", "https://allowed.test/again").unwrap();
    assert_eq!(lock(&wire.seen).len(), 3);
    for request in lock(&wire.seen).iter() {
        for (name, _) in &request.headers {
            assert!(!matches!(name.as_str(), "cookie" | "authorization" | "referer"), "{name}");
        }
    }
    // An error page is the mod's to read, not a failure.
    host.turn_blocking(MOD, "fetch", "https://allowed.test/missing").unwrap();
    assert_eq!(text(&host), "#text \"nothing here\"");
}

#[test]
fn another_site_is_refused_before_the_wire_and_so_is_a_redirect_to_one() {
    let wire = Arc::new(Wire::default());
    let (host, _dir) = granted(&wire, limits());
    for elsewhere in [
        "https://elsewhere.test/",
        "https://allowed.test.elsewhere.test/",
        "http:/elsewhere.test://allowed.test/",
        "https://me:pw@allowed.test/",
        "gemini://allowed.test/",
        "file:///etc/hosts",
    ] {
        let line = host.turn_blocking(MOD, "fetch", elsewhere).unwrap();
        assert!(line.contains("refused"), "{elsewhere}: {line}");
    }
    assert!(wire.urls().is_empty(), "{:?}", wire.urls());

    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/away").unwrap();
    assert!(line.contains("redirects to elsewhere.test"), "{line}");
    assert_eq!(wire.urls(), ["https://allowed.test/away"], "the other site heard nothing");
    // One between two named sites is followed.
    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/near").unwrap();
    assert_eq!(line, "turn fetch: applied, rev 1");
    assert_eq!(text(&host), "#text \"body of /plain\"");
}

#[test]
fn the_browsers_size_and_time_limits_hold() {
    let wire = Arc::new(Wire::default());
    let tight = ResourceFetchPolicy {
        max_response_bytes: 1024,
        timeout: Duration::from_millis(200),
        ..limits()
    };
    let (host, _dir) = granted(&wire, tight);
    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/large").unwrap();
    assert!(line.contains("refused"), "{line}");
    let started = Instant::now();
    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/slow").unwrap();
    assert!(line.contains("no response within"), "{line}");
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(wire.dropped.load(Ordering::SeqCst), 1, "the request was given up");
}

/// The ends of turns begun with [`ModProjectHost::turn`].
fn ends(host: &ModProjectHost) -> mpsc::Receiver<TurnEnd> {
    let (tx, rx) = mpsc::channel();
    host.on_turn(Box::new(move |end| tx.send(end).unwrap()));
    rx
}

/// Wait until the wire has `n` requests: the turn is standing at its fetch.
fn until_asked(wire: &Wire, n: usize) {
    let started = Instant::now();
    while lock(&wire.seen).len() < n {
        assert!(started.elapsed() < Duration::from_secs(20), "the mod never asked");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_slow_site_holds_up_nothing_and_detaching_ends_the_fetch() {
    let wire = Arc::new(Wire::default());
    let (host, _dir) = granted(&wire, limits());
    let ended = ends(&host);
    let started = Instant::now();
    host.turn(MOD, "fetch", "https://allowed.test/slow").unwrap();
    until_asked(&wire, 1);
    // The calls the window makes while a turn runs.
    let row = host.listing().rows.remove(0);
    assert_eq!(row.status, "Attached, revision 0, running turn fetch");
    assert!(row.attached);
    assert_eq!(row.document[2].trim(), "#text \"Hello\"");
    let busy = host.turn(MOD, "set", "Two").unwrap_err();
    assert!(busy.contains("still running turn 'fetch'"), "{busy}");
    assert!(host.reload(MOD).unwrap_err().contains("still running"));
    assert!(host.attach(MOD).unwrap_err().contains("already attached"));
    host.detach(MOD).unwrap();
    assert_eq!(host.listing().rows[0].status, "Not attached");
    assert!(started.elapsed() < Duration::from_secs(12), "nothing waited for the site");

    // The turn ends unheard, and the mod can be attached and run again.
    while wire.dropped.load(Ordering::SeqCst) == 0 {
        assert!(started.elapsed() < Duration::from_secs(12), "the fetch outlived its mod");
        std::thread::sleep(Duration::from_millis(5));
    }
    host.attach(MOD).unwrap();
    host.turn(MOD, "fetch", "https://allowed.test/plain").unwrap();
    let TurnEnd::Done { result, .. } = ended.recv_timeout(Duration::from_secs(20)).unwrap() else {
        panic!("a document's turn ends done");
    };
    assert_eq!(result.unwrap(), "turn fetch: applied, rev 1", "the first end heard is the second turn's");
}

#[test]
fn revoking_the_network_ends_a_fetch_under_way_and_refuses_the_next() {
    let wire = Arc::new(Wire::default());
    let (host, _dir) = granted(&wire, limits());
    let ended = ends(&host);
    host.turn(MOD, "fetch", "https://allowed.test/slow").unwrap();
    until_asked(&wire, 1);
    host.set_grant(MOD, "network", false).unwrap();
    let TurnEnd::Done { result, .. } = ended.recv_timeout(Duration::from_secs(12)).unwrap() else {
        panic!("a document's turn ends done");
    };
    let line = result.unwrap();
    assert!(line.contains("network access has ended"), "{line}");
    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/plain").unwrap();
    assert!(line.contains("network access has ended"), "{line}");
    assert_eq!(wire.urls().len(), 1);
    // The rest of the mod goes on.
    assert_eq!(host.turn_blocking(MOD, "set", "On").unwrap(), "turn set: applied, rev 1");
}

#[test]
fn a_grant_covers_the_sites_it_was_given_for() {
    let wire = Arc::new(Wire::default());
    let (host, dir) = granted(&wire, limits());
    assert_eq!(host.listing().rows[0].sites, ["allowed.test", "*.wild.test"]);
    // It outlasts a restart, and a manifest that names fewer sites.
    let again = ModProjectHost::open(dir.path());
    assert_eq!(again.listing().rows[0].capabilities, [("network".to_string(), true)]);
    manifest(dir.path(), "\"allowed.test\"");
    host.reload(MOD).unwrap();
    let line = host.turn_blocking(MOD, "fetch", "https://a.wild.test/plain").unwrap();
    assert!(line.contains("outside this script's net origins"), "{line}");
    // A site the user was not shown ends it, at a reload and at a start.
    manifest(dir.path(), "\"allowed.test\", \"new.test\"");
    let why = host.reload(MOD).unwrap_err();
    assert!(why.contains("import mere:script/net is not granted"), "{why}");
    let again = ModProjectHost::open(dir.path());
    assert_eq!(again.listing().rows[0].capabilities, [("network".to_string(), false)]);
    host.set_grant(MOD, "network", true).unwrap();
    host.reload(MOD).unwrap();
    host.turn_blocking(MOD, "fetch", "https://new.test/plain").unwrap();
    assert_eq!(wire.urls(), ["https://new.test/plain"]);
}

#[test]
fn offline_and_fixtures_reach_no_network() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let dir = tempfile::tempdir().unwrap();
    let host = ModProjectHost::open(dir.path());
    host.set_network(ModNetwork::offline(attempts.clone()));
    installed(&host, dir.path());
    host.attach(MOD).unwrap();
    let line = host.turn_blocking(MOD, "fetch", "https://allowed.test/").unwrap();
    assert!(line.contains("Network acquisition is disabled"), "{line}");
    assert_eq!(attempts.load(Ordering::SeqCst), 1);

    let wire = Arc::new(Wire::default());
    let (host, dir) = granted(&wire, limits());
    let fixtures = dir.path().join(PROJECTS_DIR).join(MOD).join("fixtures");
    std::fs::remove_dir_all(&fixtures).unwrap();
    std::fs::create_dir_all(&fixtures).unwrap();
    std::fs::write(
        fixtures.join("net.toml"),
        "[document]\ntree = \"\"\"\nbody\n  #text \"Hello\"\n\"\"\"\n\
         [[turn]]\nkind = \"fetch\"\npayload = \"https://allowed.test/\"\n\
         [expect]\ndom = \"\"\"\nbody\n  #text \"Hello\"\n\"\"\"\n\
         log = [\"1 fetch: refused (fetch failed: fixtures run without the network)\"]\n",
    )
    .unwrap();
    assert_eq!(host.run_fixtures(MOD).unwrap(), "1 of 1 fixtures passed");
    assert!(wire.urls().is_empty());
}

fn page() -> Box<dyn DocumentSession<Scene>> {
    let body = "<!doctype html><html><head></head><body><h1>Before</h1></body></html>";
    let request = SessionSpawnRequest::new("https://example.test/page").with_body(body);
    let mut session = genet_documents::LiverySessionEngine::new(LocalFetcher)
        .spawn(&request.with_viewport(480, 320))
        .expect("a Livery page");
    let _ = session.frame(480, 320);
    session
}

fn heading(session: &dyn DocumentSession<Scene>) -> String {
    let view = document_host::dom_view::snapshot(livery_dom(session).expect("Livery"), 0);
    view.nodes.iter().find(|n| n.kind == "#text").map(|n| n.text.clone()).unwrap_or_default()
}

#[test]
fn a_page_mod_fetches_on_a_worker_and_the_page_changes_only_at_the_replay() {
    let wire = Arc::new(Wire::default());
    let (host, _dir) = granted(&wire, limits());
    host.detach(MOD).unwrap();
    let ended = ends(&host);
    let mut session = page();
    let binding = PageBinding { node: uuid::Uuid::nil(), admission: None, session: (1, 1) };
    host.attach_page(MOD, binding, livery_dom(session.as_ref()).unwrap()).unwrap();

    host.turn(MOD, "fetch", "https://allowed.test/plain").unwrap();
    let end = ended.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(matches!(&end, TurnEnd::Replay { id } if id == MOD), "{end:?}");
    assert_eq!(heading(session.as_ref()), "Before", "the worker does not touch the page");
    assert_eq!(host.page_binding(MOD), Some(binding));
    assert!(host.turn(MOD, "set", "x").is_err(), "one turn at a time, its replay included");
    let line = host.replay_page_turn(MOD, session.as_mut()).unwrap();
    assert!(line.starts_with("turn fetch: applied, rev 1, page restyled "), "{line}");
    assert_eq!(heading(session.as_ref()), "body of /plain");

    // The page goes away during the next one: its end is not heard.
    host.turn(MOD, "fetch", "https://allowed.test/slow").unwrap();
    until_asked(&wire, 2);
    assert_eq!(host.page_binding(MOD), Some(binding));
    host.detach_page(MOD, "its page was replaced");
    assert_eq!(host.page_binding(MOD), None);
    assert_eq!(host.listing().rows[0].status, "Not attached (detached: its page was replaced)");
    assert!(host.replay_page_turn(MOD, session.as_mut()).is_none());
    assert_eq!(heading(session.as_ref()), "body of /plain");
}
