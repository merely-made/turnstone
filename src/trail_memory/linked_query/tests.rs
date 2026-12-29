use super::*;
use crate::{
    content::FetchedDocument,
    panes::{GraphId, SessionId},
    research::{ClipAccess, Context},
    source_capture::{CaptureRequest, SourceIdentity},
};
use std::{fs, path::PathBuf};

const CITES: &str = "http://purl.org/spar/cito/cites";
const TARGET: &str = "https://example.org/work";

fn capture(
    store: &mut FjallStore,
    custody: &SourceCustody,
    session: SessionId,
    graph: GraphId,
    node: Uuid,
    document: &str,
    subject: &str,
    at: u64,
) -> (Admission, String) {
    let payload = serde_json::json!({"@id":subject,CITES:{"@id":TARGET}}).to_string();
    let html = format!(
        "<html><head><script type=\"application/ld+json\">{payload}</script></head><body><main>A retained page.</main></body></html>"
    );
    let response = FetchedDocument {
        bytes: html.as_bytes().to_vec(),
        body: html,
        effective_url: Some(document.into()),
        content_type: Some("text/html".into()),
        http_response: None,
        acquired_at_ms: at,
    };
    let request = CaptureRequest {
        id: Uuid::new_v4(),
        session,
        graph,
        node,
        url: document.into(),
        source: Some(SourceIdentity::of(&response)),
        keep: true,
    };
    let stored =
        sealed_capture::capture_request(store, custody.sealer.as_ref(), &request, Some(&response))
            .unwrap();
    sealed_capture::acknowledge(store, custody.sealer.as_ref(), &request).unwrap();
    (
        Admission {
            key: Key {
                session,
                graph,
                node,
                annotation_manifest: stored.annotation_manifest,
            },
            occurrence: 0,
            title: subject.into(),
            url: document.into(),
            error: None,
        },
        payload,
    )
}

fn catalog_file(dir: &Path) -> PathBuf {
    let mut waiting = vec![dir.join("linked-queries")];
    while let Some(next) = waiting.pop() {
        for entry in fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else if path.ends_with(CATALOG) {
                return path;
            }
        }
    }
    panic!("no catalog was written");
}

#[test]
fn linked_query_reopens_and_rebinds_only_disclosed_revision() {
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::from_uuid(Uuid::from_u128(1));
    let graph = GraphId::from_uuid(Uuid::from_u128(2));
    let generation = Uuid::new_v4();
    let dir = root
        .path()
        .join(session.as_uuid().to_string())
        .join("memory");
    let sealed = dir.join("sealed");
    fs::create_dir_all(&sealed).unwrap();
    let custody = crate::trail_memory::custody_test_fixture::custody();
    let mut store = FjallStore::open(&sealed).unwrap();
    let (a, first) = capture(
        &mut store,
        &custody,
        session,
        graph,
        Uuid::from_u128(3),
        "https://example.org/a",
        "urn:edition:first",
        1,
    );
    let (b, second) = capture(
        &mut store,
        &custody,
        session,
        graph,
        Uuid::from_u128(4),
        "https://example.org/b",
        "urn:edition:second",
        2,
    );
    let (newer, _) = capture(
        &mut store,
        &custody,
        session,
        graph,
        Uuid::from_u128(3),
        "https://example.org/a",
        "urn:edition:new",
        3,
    );
    let bridge = Bridge::default();
    bridge.set_available(true);
    bridge.access(Some(ClipAccess {
        root: root.path().into(),
        sealer: custody.sealer.clone(),
        epoch: custody.epoch.clone(),
    }));
    let context = |admissions| Context {
        session,
        generation,
        admissions,
        clips: vec![],
    };
    bridge.project(context(vec![a.clone(), b.clone(), newer.clone()]));
    let profile = selected_profile().unwrap();
    let scope = Stamp::current(&bridge).unwrap().scope();
    let ids = vec![linked_queries::source_id(&a), linked_queries::source_id(&b)];
    assert_eq!(ids[0], linked_queries::source_id(&newer));
    let view = turnstone_ontology::SavedView::new(
        "Citations of the work".into(),
        scope,
        ids.clone(),
        turnstone_ontology::ViewQuery::Incoming {
            record: TARGET.into(),
        },
        profile,
    )
    .unwrap();
    let bind = Operation::Create(vec![a.key.clone(), b.key.clone()]);
    let execute = |view: &turnstone_ontology::SavedView, op, store: &FjallStore| {
        let job = Request {
            token: Uuid::new_v4(),
            stamp: Stamp::current(&bridge).unwrap(),
            view: Some(view.clone()),
            operation: op,
        };
        run(
            job,
            &bridge,
            &dir,
            generation,
            Some(&custody),
            Some(store),
            &Ok(StorageLimits::default()),
        )
        .result
    };
    let first_run = execute(&view, bind, &store).unwrap();
    assert_eq!(first_run.rows[0].statements[0].subject, "urn:edition:first");
    assert_eq!(
        first_run.rows[1].statements[0].subject,
        "urn:edition:second"
    );
    let empty_view = turnstone_ontology::SavedView::new(
        "Other work".into(),
        view.scope.clone(),
        ids.clone(),
        turnstone_ontology::ViewQuery::Incoming {
            record: "urn:work:other".into(),
        },
        profile,
    )
    .unwrap();
    let empty = execute(&empty_view, Operation::Run, &store).unwrap();
    assert_eq!(empty.rows.len(), 2);
    assert!(
        empty
            .rows
            .iter()
            .all(|row| row.revision.is_some() && row.statements.is_empty())
    );
    let revision = first_run.rows[0].revision.clone().unwrap();
    let path = root.path().join("query.json");
    linked_queries::export(&view, &path).unwrap();
    let reopened = linked_queries::import(&path).unwrap();
    drop(store);
    let store = FjallStore::open(&sealed).unwrap();
    let names = execute(&reopened, Operation::Catalog, &store)
        .unwrap()
        .names;
    assert_eq!(names, vec![reopened.name.clone()]);
    let restored = execute(&reopened, Operation::Named(reopened.name.clone()), &store).unwrap();
    assert_eq!(restored.rows, first_run.rows);
    let open = Operation::Open {
        source: ids[0].clone(),
        revision: revision.clone(),
    };
    assert_eq!(
        execute(&reopened, open.clone(), &store)
            .unwrap()
            .open
            .unwrap()
            .key,
        a.key
    );
    if let Some(out) = std::env::var_os("TURNSTONE_LINKED_FIXTURE_DIR").map(PathBuf::from) {
        fs::create_dir_all(&out).unwrap();
        linked_queries::export(&reopened, &out.join("query.json")).unwrap();
        fs::write(out.join("a.jsonld"), first).unwrap();
        fs::write(out.join("b.jsonld"), second).unwrap();
        fs::write(
            out.join("expected.json"),
            serde_json::to_vec_pretty(&restored.rows).unwrap(),
        )
        .unwrap();
    }
    if let Ok(domain) = std::env::var("TURNSTONE_LINKED_RESIDENT_DOMAIN") {
        let _held = crate::resident_graph::open_fixture_graph(&bridge.1, &domain).unwrap();
        let destination = execute(&reopened, Operation::Preview(domain.clone()), &store)
            .unwrap()
            .destination
            .unwrap();
        assert_eq!(destination.count, 2);
        let shared = execute(
            &reopened,
            Operation::Share {
                domain: domain.clone(),
                destination: destination.scope.clone(),
                session: destination.session.clone(),
                expected: destination.digest.clone(),
            },
            &store,
        )
        .unwrap();
        assert!(shared.message.starts_with("Shared "));
        let out = PathBuf::from(
            std::env::var_os("TURNSTONE_LINKED_FIXTURE_DIR")
                .expect("Set a fixture output directory for the resident test"),
        );
        let receipt = serde_json::json!({
            "domain": domain,
            "scope": destination.scope,
            "session": destination.session,
            "name": reopened.name,
            "statement_count": destination.count,
        });
        fs::write(
            out.join("resident-share.json"),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();
    }
    let held = || fs::read(catalog_file(&dir)).unwrap();
    let propose = Operation::ProposeBind(vec![newer.key.clone()]);
    let apply = |proposal: &linked_queries::Proposal| Operation::ApplyBind {
        keys: proposal.keys.clone(),
        expected: proposal.catalog.clone(),
    };
    let before = held();
    let first_look = execute(&reopened, propose.clone(), &store).unwrap();
    assert_eq!(held(), before, "a proposal writes nothing");
    let old = first_look.proposal.as_deref().unwrap();
    assert_eq!((old.change.before(), old.change.after()), (2, 2));
    assert_eq!(old.change.kept[0].1.subject, "urn:edition:second");
    assert_eq!(old.change.removed[0].1.subject, "urn:edition:first");
    assert_eq!(old.change.added[0].1.subject, "urn:edition:new");
    assert_eq!(old.reach, []);
    assert_eq!(old.editions[0].target.key, newer.key);
    assert!(first_look.active.is_none());

    let sibling = turnstone_ontology::SavedView::new(
        "What the first page cites".into(),
        view.scope.clone(),
        vec![ids[0].clone()],
        turnstone_ontology::ViewQuery::Incoming {
            record: TARGET.into(),
        },
        profile,
    )
    .unwrap();
    let made = execute(&sibling, Operation::Create(vec![a.key.clone()]), &store).unwrap();
    assert!(made.proposal.is_none() && made.active.is_some());
    let with_sibling = held();
    assert_ne!(with_sibling, before);
    let refused = execute(&reopened, apply(old), &store).unwrap();
    assert_eq!(held(), with_sibling, "an older catalog is refused");
    assert!(refused.message.contains("nothing was applied"));
    let proposal = refused.proposal.as_deref().unwrap();
    assert_eq!(proposal.reach[0].view, sibling.name);
    let reach = proposal.reach[0].change.as_ref().unwrap();
    assert_eq!((reach.added.len(), reach.removed.len()), (1, 1));

    let mut third = sibling.clone();
    third.name = "Another reader of the first page".into();
    let shared = Operation::Create(vec![newer.key.clone()]);
    let asks = execute(&third, shared, &store).unwrap();
    assert_eq!(asks.proposal.unwrap().reach.len(), 2);
    assert_eq!(
        held(),
        with_sibling,
        "a new query that changes others asks first"
    );

    let changed = execute(&reopened, apply(proposal), &store).unwrap();
    assert_ne!(held(), with_sibling);
    assert_eq!(changed.rows, refused.rows, "applied as previewed");
    assert!(changed.proposal.is_none());
    assert_eq!(changed.rows[0].statements[0].subject, "urn:edition:new");
    assert_ne!(changed.rows[0].revision.as_deref(), Some(revision.as_str()));
    assert!(execute(&reopened, open, &store).is_err());
    bridge.project(context(vec![a.clone(), b]));
    let withdrawn = execute(&reopened, Operation::Run, &store).unwrap();
    assert_eq!(withdrawn.rows[0].revision, None);
    assert_eq!(withdrawn.rows[1], restored.rows[1]);
    let stale = Request {
        token: Uuid::new_v4(),
        stamp: Stamp::current(&bridge).unwrap(),
        view: Some(reopened),
        operation: Operation::Run,
    };
    bridge.set_available(false);
    assert!(
        run(
            stale,
            &bridge,
            &dir,
            generation,
            Some(&custody),
            Some(&store),
            &Ok(StorageLimits::default())
        )
        .result
        .is_err()
    );
}

#[test]
fn kept_queries_read_all_three_syntaxes_with_the_document_base() {
    let html = format!(
        r#"<html><head><base href="https://example.org/">
       <script type="application/ld+json">{{"@id":"json","{CITES}":{{"@id":"work"}}}}</script>
       </head><body>
       <div about="rdfa"><a property="{CITES}" href="work">paper</a></div>
       <div itemscope itemid="micro" itemtype="https://schema.org/Article">
         <a itemprop="{CITES}" href="work">paper</a>
       </div></body></html>"#
    );
    let address = url::Url::parse("https://other.example/from").unwrap();
    let claims = query_claims(&html, &address).unwrap();
    let mut subjects: Vec<_> = claims
        .blocks
        .iter()
        .flat_map(|b| &b.quads)
        .filter(|q| {
            q.predicate.as_str() == CITES
                && q.object == Term::NamedNode(oxrdf::NamedNode::new(TARGET).unwrap())
        })
        .map(|q| q.subject.to_string())
        .collect();
    subjects.sort();
    assert_eq!(
        subjects,
        [
            "<https://example.org/json>",
            "<https://example.org/micro>",
            "<https://example.org/rdfa>"
        ]
    );
    assert!(query_claims("<p>plain</p>", &address).is_err());
}
