use std::sync::atomic::Ordering;
use std::time::Instant;

use graphshell_host::mere_host::{SelectedPersonaRef, fixture_handlers};
use incipit_session::access::AccessContext;
use muniment::MemoryBackend;

use super::*;
use crate::capture::tests::RejectingApplyBackend;

const PERSONA: &str = "graphshell://local-scope/test";
const PAGE: &str = "https://garden.example/notes/compost";
const BASE: &str = "https://garden.example/notes/2026/";
const HTML: &str = concat!(
    "<body><p>First <a href='../bins#lid' rel='next'>Cafe\u{301} bins</a> near the shed.</p>",
    "<p>Later, the same <a href='../bins#lid'>Cafe\u{301} bins</a> in winter.</p>",
    "<p><a href='https://worms.example/'>worms</a> <a href='#top'>top</a> ",
    "<a href='../bins#base'><img alt='Map'></a></p></body>",
);

fn selected() -> SelectedPersonaRef {
    SelectedPersonaRef {
        persona: PERSONA.into(),
        profile: "profile:page-links".into(),
    }
}

fn page(html: &str, at_ms: u64) -> ObservedPage {
    ObservedPage {
        url: format!("{PAGE}#section"),
        base: BASE.into(),
        title: " Compost ".into(),
        html: html.into(),
        coverage: PageCoverage::default(),
        private: false,
        at_ms,
    }
}

fn policy() -> HistoryCapturePolicy {
    HistoryCapturePolicy::consented()
}

fn host<B: CaptureBackend>(backend: B) -> MereHost<B> {
    MereHost::fixture(backend, selected(), fixture_handlers()).unwrap()
}

async fn keep<B: CaptureBackend>(
    host: &mut MereHost<B>,
    store: &B,
    pages: Vec<ObservedPage>,
) -> Result<PageLinkSummary, CaptureError> {
    keep_pages(host, store, &policy(), pages, PageLinkLimits::default(), PERSONA, 9).await
}

fn neighbors<B: Backend>(host: &MereHost<B>, address: &str) -> Vec<String> {
    let id = host.graph().get_node_by_url(address).unwrap().1.id;
    let mut held: Vec<_> = own_statements(host, id, &asserter(PERSONA))
        .unwrap()
        .into_keys()
        .map(|id| host.graph().get_node_by_id(id).unwrap().1.url().to_string())
        .collect();
    held.sort();
    held
}

#[test]
fn repeated_links_keep_their_own_context_against_the_page_base() {
    let record = extract(&page(HTML, 1), &policy(), PageLinkLimits::default()).unwrap();
    let bins = "https://garden.example/notes/bins";
    assert_eq!(record.url, PAGE);
    assert_eq!(record.title, "Compost");
    assert_eq!(record.shown, [bins, "https://worms.example/", BASE], "#top follows the base");
    assert_eq!(record.total_occurrences, 5);
    let same: Vec<_> = record.to_address(bins).collect();
    assert_eq!(same.len(), 3, "one address, three places");
    assert_eq!(same[0].target.as_deref(), Some("https://garden.example/notes/bins#lid"));
    assert_eq!(same[2].target.as_deref(), Some("https://garden.example/notes/bins#base"));
    let contexts: Vec<_> = same[..2]
        .iter()
        .map(|link| link.context.as_ref().unwrap())
        .collect();
    assert_eq!(contexts[0].exact, "Cafe\u{301} bins");
    assert_eq!(contexts[0].exact, contexts[1].exact);
    assert!(contexts[0].prefix.ends_with("First "), "{:?}", contexts[0].prefix);
    assert!(contexts[1].suffix.contains("in winter"), "{:?}", contexts[1].suffix);
    assert_ne!(contexts[0].start, contexts[1].start);
    assert!(same[2].context.is_none(), "an image link has no text range");
    assert_eq!(record.occurrences[3].href, "#top");
}

#[test]
fn a_fragment_of_the_page_itself_is_evidence_but_not_a_neighbor() {
    let mut own = page("<a href='#top'>top</a><a href='?q=1'>q</a>", 1);
    own.base = PAGE.into();
    let record = extract(&own, &policy(), PageLinkLimits::default()).unwrap();
    assert!(record.occurrences[0].target.is_some());
    assert!(record.occurrences[0].address.is_none());
    assert_eq!(record.shown, [format!("{PAGE}?q=1")]);
    let mut strict = policy();
    strict.strip_query = true;
    let record = extract(&own, &strict, PageLinkLimits::default()).unwrap();
    assert!(record.shown.is_empty());
}

#[test]
fn policy_bounds_and_damage_are_refused_or_reported() {
    let limits = PageLinkLimits::default();
    let mut private = page(HTML, 1);
    private.private = true;
    assert!(extract(&private, &policy(), limits).is_none());
    assert!(extract(&page(" ", 1), &policy(), limits).is_none());
    assert!(extract(&page(&"x".repeat(MAX_HTML_BYTES + 1), 1), &policy(), limits).is_none());
    let deep = format!("{}<a href='/x'>x</a>", "<div>".repeat(MAX_DEPTH + 5));
    assert!(extract(&page(&deep, 1), &policy(), limits).is_none());
    let mut excluded = policy();
    excluded.excluded_origins.insert("https://worms.example".into());
    let record = extract(&page(HTML, 1), &excluded, limits).unwrap();
    assert_eq!(record.shown, ["https://garden.example/notes/bins", BASE]);
    excluded.excluded_origins.insert("https://garden.example".into());
    assert!(extract(&page(HTML, 1), &excluded, limits).is_none());

    let mut covered = page(HTML, 1);
    covered.coverage.frames = 1;
    covered.coverage.truncated = true;
    let record = extract(&covered, &policy(), PageLinkLimits { targets: 1 }).unwrap();
    assert_eq!((record.shown.len(), record.total_targets), (1, 3));
    let limits = record.limits().join(" ");
    for expected in ["larger than the limit", "1 of 3 linked addresses", "1 frame was not read"] {
        assert!(limits.contains(expected), "{limits}");
    }
}

#[test]
fn embedded_data_is_read_as_the_authors_statements_and_damage_is_named() {
    const BLOCK: &str = r#"{"@context":"https://schema.org","@id":"","@type":"Article",
        "name":"Compost","author":{"@type":"Person","name":"Ana"},"isBasedOn":"/bins"}"#;
    let html = format!(
        "<head><script type='application/ld+json'>{BLOCK}</script>\
         <script type='application/ld+json'>{{nope</script></head><body>x</body>"
    );
    let mut held = page(&html, 1);
    held.base = PAGE.into();
    held.coverage.data_blocks = 2;
    let record = extract(&held, &policy(), PageLinkLimits::default()).unwrap();
    let read = record.statements.as_ref().unwrap();
    assert_eq!((read.blocks, read.unread.len()), (2, 1));
    let said = |about: &str, name: &str| {
        read.kept
            .iter()
            .find(|held| held.about == about && held.property_name() == name)
            .unwrap_or_else(|| panic!("{name} of {about} in {:?}", read.kept))
    };
    assert_eq!(said(PAGE, "name").value, "Compost");
    let source = said(PAGE, "isBasedOn");
    assert_eq!(source.value, "https://garden.example/bins");
    assert!(source.value_is_address);
    let author = said(PAGE, "author");
    assert!(author.value.starts_with("_:") && !author.value_is_address);
    assert_eq!(said(&author.value, "name").value, "Ana");
    let limits = record.limits().join(" ");
    assert!(limits.contains("could not be read"), "{limits}");
    assert!(!limits.contains("not interpreted"), "{limits}");

    let mut earlier = serde_json::to_value(&record).unwrap();
    earlier.as_object_mut().unwrap().remove("statements");
    let earlier: KeptPageLinks = serde_json::from_value(earlier).unwrap();
    assert!(
        earlier
            .limits()
            .join(" ")
            .contains("2 embedded data blocks")
    );
}

#[test]
fn a_recapture_replaces_its_own_links_and_leaves_the_persons() {
    pollster::block_on(async {
        let store = MemoryBackend::new();
        let mut host = host(store.clone());
        assert_eq!(keep(&mut host, &store, vec![page(HTML, 1)]).await.unwrap().kept, 1);
        let bins = "https://garden.example/notes/bins";
        let worms = "https://worms.example/";
        assert_eq!(neighbors(&host, PAGE), [BASE, bins, worms]);
        let again = keep(&mut host, &store, vec![page(HTML, 2)]).await.unwrap();
        assert_eq!((again.kept, again.unchanged), (0, 1));
        assert_eq!(neighbors(&host, PAGE), [BASE, bins, worms]);

        let id = host.graph().get_node_by_url(PAGE).unwrap().1.id;
        host.create_linked_address(id, worms, "").unwrap();
        let changed = page("<body><a href='/tools'>tools</a></body>", 3);
        keep(&mut host, &store, vec![changed]).await.unwrap();
        assert_eq!(neighbors(&host, PAGE), ["https://garden.example/tools"]);
        let worms_id = host.graph().get_node_by_url(worms).unwrap().1.id;
        let link = inspect_link(host.graph(), LinkTarget::new(id, worms_id)).unwrap();
        assert_eq!(
            link.records.iter().map(|record| record.statements.len()).sum::<usize>(),
            1,
            "the person's own link to the same address stays"
        );
        let held = ResourceCaptureStore::new(&store).for_url(PAGE).await.unwrap();
        assert_eq!(held.len(), 1, "the replaced capture is not kept");
        assert_eq!(held[0].content, CaptureContent::ObservedDocument);
    });
}

#[test]
fn evidence_reopens_from_the_store_and_a_damaged_record_is_refused() {
    pollster::block_on(async {
        let store = MemoryBackend::new();
        let mut first = host(store.clone());
        keep(&mut first, &store, vec![page(HTML, 1)]).await.unwrap();
        drop(first);
        let reopened = MereHost::open(
            store.clone(),
            selected(),
            fixture_handlers(),
            AccessContext {
                persona: PERSONA.into(),
                device: "device".into(),
                at_ms: 6_000,
            },
        )
        .await
        .unwrap();
        assert_eq!(neighbors(&reopened, PAGE).len(), 3);
        let record = load(&store, PAGE).await.unwrap().unwrap();
        assert_eq!(
            record,
            extract(&page(HTML, 1), &policy(), PageLinkLimits::default()).unwrap()
        );
        let observation = record.observation(&record.occurrences[1]);
        assert_eq!(observation.acquisition, ObservationSource::ObservedDocument);
        assert!(load(&store, "https://garden.example/none").await.unwrap().is_none());

        let mut damaged = record;
        damaged.html.push_str("<!-- edited -->");
        store
            .put(&record_key(PAGE), &serde_json::to_vec(&damaged).unwrap())
            .await
            .unwrap();
        assert!(load(&store, PAGE).await.is_err());
    });
}

#[test]
fn forgetting_deletes_the_capture_and_only_what_it_made() {
    pollster::block_on(async {
        for remove in [false, true] {
            let store = MemoryBackend::new();
            let mut host = host(store.clone());
            let worms = "https://worms.example/";
            host.create_address(worms, "Mine").unwrap();
            keep(&mut host, &store, vec![page(HTML, 1)]).await.unwrap();
            let (touched, _) = host.graph().get_node_by_url(BASE).unwrap();
            host.set_facet(touched, "person.note/v1", serde_json::json!("mine")).unwrap();
            let done = forget_page(&mut host, &store, &policy(), PAGE, remove, PERSONA, 10)
                .await
                .unwrap();
            assert!(done);
            assert!(load(&store, PAGE).await.unwrap().is_none());
            assert!(ResourceCaptureStore::new(&store).for_url(PAGE).await.unwrap().is_empty());
            let graph = host.graph();
            assert!(graph.get_node_by_url(worms).is_some(), "an earlier object stays");
            assert!(graph.get_node_by_url(BASE).is_some(), "an object with a note stays");
            assert_eq!(graph.get_node_by_url(PAGE).is_none(), remove);
            let bins = graph.get_node_by_url("https://garden.example/notes/bins");
            assert_eq!(bins.is_none(), remove);
            if !remove {
                assert!(neighbors(&host, PAGE).is_empty());
            }
            assert!(
                !forget_page(&mut host, &store, &policy(), PAGE, remove, PERSONA, 11)
                    .await
                    .unwrap()
            );
        }
    });
}

#[test]
fn a_refused_write_leaves_neither_graph_nor_capture() {
    pollster::block_on(async {
        let store = RejectingApplyBackend::new();
        let mut host = host(store.clone());
        store.reject.store(true, Ordering::SeqCst);
        assert!(keep(&mut host, &store, vec![page(HTML, 1)]).await.is_err());
        assert!(host.graph().get_node_by_url(PAGE).is_none());
        assert!(load(&store, PAGE).await.unwrap().is_none());
        store.reject.store(false, Ordering::SeqCst);
        assert_eq!(keep(&mut host, &store, vec![page(HTML, 1)]).await.unwrap().kept, 1);
        assert_eq!(neighbors(&host, PAGE).len(), 3);
    });
}

#[test]
fn a_page_at_the_size_limit_extracts_in_bounded_time() {
    let link = "<p>Some words before <a href='/p/N'>a link</a> and some after it.</p>";
    let html: String = (0..5000).map(|index| link.replace('N', &index.to_string())).collect();
    assert!(html.len() < MAX_HTML_BYTES);
    let started = Instant::now();
    let record = extract(&page(&html, 1), &policy(), PageLinkLimits::default()).unwrap();
    eprintln!("extracted {} bytes in {:?}", html.len(), started.elapsed());
    assert_eq!(record.occurrences.len(), MAX_OCCURRENCES);
    assert_eq!(record.shown.len(), 64);
    assert!(record.limits().iter().any(|limit| limit.contains("4096 of 5000")));
}
