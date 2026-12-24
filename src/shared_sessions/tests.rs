use super::*;
use crate::identity::{CUSTODY_APP, app_declaration};
use crate::session::manifest_store::ManifestStore;
use browsing::{Browsing, DOMAIN, VOCABULARY};
use domain_store::{Attached, DomainUse, Embedded, Resident, SESSION};
use identity::PersonaId;
use kernel::graph::CapturedDelta;
use mere_resident::embedded_reservoir::{ReservoirAttachment, ReservoirAttachmentOptions};
use mere_resident::test_custody;
use ostiary::app_admission::AppId;
use pandect::GraphSessionManifest;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command as Process;

mod guest;

const ROOT: &str = "TURNSTONE_SHARED_TEST_ROOT";
const SEED: [u8; 32] = [0x57; 32];
const PAGE: uuid::Uuid = uuid::Uuid::from_u128(1);
const OTHER: uuid::Uuid = uuid::Uuid::from_u128(2);

fn resident(root: &Path) -> Resident {
    let name = root.file_name().unwrap().to_string_lossy();
    #[cfg(windows)]
    let endpoint = format!(r"\\.\pipe\turnstone-{name}");
    #[cfg(not(windows))]
    let endpoint = format!("/tmp/turnstone-{name}.sock");
    Resident {
        endpoint,
        shared_root: root.join("shared"),
        vault_dir: root.join("vault"),
    }
}

fn embed(resident: &Resident, persona: PersonaId) -> Embedded {
    let custody = test_custody::in_memory("browsing", "Synthetic reader", SEED);
    let options = ReservoirAttachmentOptions {
        endpoint: resident.endpoint.clone(),
        application: AppId::new(CUSTODY_APP),
        declaration: app_declaration(),
        grants: Vec::new(),
        shared_root: resident.shared_root.clone(),
        persona,
        domain: catchment::DomainId::new(DOMAIN).unwrap(),
        session_duration: SESSION,
    };
    Embedded::hold(CUSTODY_APP, async move || {
        ReservoirAttachment::open(options, || async { Ok(custody) })
            .await
            .map_err(|error| error.to_string())
    })
    .unwrap()
}

fn attach(resident: &Resident) -> Attached {
    let used = DomainUse {
        app: CUSTODY_APP,
        declaration: app_declaration(),
        domain: DOMAIN,
        title: "Browsing",
        vocabulary: VOCABULARY,
        rules: Browsing,
    };
    Attached::open(&used, resident.endpoint.clone(), None, None).unwrap()
}

fn files(at: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(at).into_iter().flatten() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.append(&mut files(&path));
        } else {
            found.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    found
}

fn edited(graph: &Graph, edit: CapturedDelta) -> Graph {
    let mut graph = graph.clone();
    replay_captured_deltas_onto(&mut graph, vec![edit]);
    graph
}

fn page(graph: &Graph, id: uuid::Uuid) -> Graph {
    edited(
        graph,
        CapturedDelta::ReplayAddNodeWithIdIfMissing {
            id: id.to_string(),
            url: format!("https://{id}.test/"),
            position: [0.0, 0.0],
        },
    )
}

fn titled(graph: &Graph, title: &str) -> Graph {
    edited(
        graph,
        CapturedDelta::ReplaySetNodeTitleById {
            node_id: PAGE.to_string(),
            title: title.into(),
        },
    )
}

fn faceted(graph: &Graph, facet: &str, value: serde_json::Value) -> Graph {
    edited(
        graph,
        CapturedDelta::ReplaySetNodeFacetById {
            node_id: PAGE.to_string(),
            facet: facet.into(),
            value_json: value.to_string(),
        },
    )
}

fn title(graph: &Graph) -> String {
    graph.get_node_by_id(PAGE).unwrap().1.title.clone()
}

struct Device {
    root: PathBuf,
    copies: SharedCopies,
    folders: Folders,
    manifests: ManifestStore,
    live: Graph,
    id: SessionId,
}

impl Device {
    fn new(root: PathBuf) -> Self {
        let sessions = crate::session::sessions_root(&root);
        Self {
            copies: SharedCopies::under(&root),
            folders: Folders {
                sessions: sessions.clone(),
            },
            manifests: ManifestStore::with_root(sessions),
            live: Graph::new(),
            id: SessionId::new(),
            root,
        }
    }

    fn listed(&mut self, id: SessionId) {
        let graph = pandect::GraphId::new();
        self.manifests.insert(GraphSessionManifest::new(id, graph));
        self.manifests.flush_dirty().unwrap();
    }

    fn look(&mut self, domain: &Attached) -> usize {
        let found = reconcile(domain, &self.copies, &self.folders).unwrap();
        for Found { id, .. } in &found {
            self.id = *id;
            self.listed(*id);
            let directory = crate::session::session_dir(&self.root, *id);
            let input = crate::session::try_load_session_graph_locked(&directory).unwrap();
            self.live = input.unwrap().graph;
        }
        found.len()
    }

    fn exchange(&mut self, domain: &Attached, choice: Option<Side>) -> Exchange {
        let out = Outgoing {
            local: self.id,
            graph: Arc::new(self.live.clone()),
            session: Session {
                name: Some("Trip".into()),
                created_at_ms: 1,
                changed_at_ms: 1,
                parent: None,
            },
        };
        let ended = super::exchange(domain, &self.copies, &out, choice).unwrap();
        if let Exchange::Arrived { sent, now } = &ended {
            take_in(&mut self.live, sent, now).unwrap();
            let next = self.exchange(domain, None);
            assert!(matches!(next, Exchange::Even), "the next save settles it");
        }
        ended
    }
}

#[test]
fn a_session_follows_a_person_and_older_folders_are_untouched() {
    let root = tempfile::tempdir().unwrap();
    let output = Process::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "--nocapture"])
        .arg("shared_sessions::tests::embedded_child")
        .env(ROOT, root.path())
        .env("LOCALAPPDATA", root.path().join("settings"))
        .env("XDG_DATA_HOME", root.path().join("settings"))
        .output()
        .unwrap();
    let said = [output.stdout, output.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

#[test]
#[ignore = "launched in its own process with its own directories by the test above"]
fn embedded_child() {
    let root = PathBuf::from(std::env::var_os(ROOT).expect("the parent's directory"));
    let resident = resident(&root);
    let persona =
        test_custody::start_wallet(&resident.shared_root, SEED, "Synthetic reader").unwrap();
    guest::install(&resident.shared_root, persona);
    let first = embed(&resident, persona);
    let domain = attach(&resident);

    let mut here = Device::new(root.join("here"));
    let mut there = Device::new(root.join("there"));
    let older = SessionId::new();
    here.listed(older);
    let older_folder = crate::session::session_dir(&here.root, older);
    crate::session::save_session_graph(&older_folder, &page(&Graph::new(), OTHER));
    let before = files(&older_folder);

    let started = here.id;
    here.listed(started);
    here.copies.start(started).unwrap();
    here.live = faceted(
        &page(&Graph::new(), PAGE),
        "web.form_draft",
        serde_json::json!("secret"),
    );
    assert!(matches!(here.exchange(&domain, None), Exchange::Even));
    assert_eq!(here.look(&domain), 0);
    assert_eq!(
        there.look(&domain),
        1,
        "the session reaches the other device"
    );
    assert_eq!(there.look(&domain), 0);
    assert_eq!(there.live.nodes().count(), 1);
    let draft = periplus::FacetId::new("web.form_draft");
    assert!(there.live.facets().get(&PAGE, &draft).is_none());

    here.live = page(&here.live, OTHER);
    there.live = titled(&there.live, "Read there");
    assert!(matches!(here.exchange(&domain, None), Exchange::Even));
    assert!(matches!(
        there.exchange(&domain, None),
        Exchange::Arrived { .. }
    ));
    there.live = titled(&there.live, "Read again there");
    assert!(matches!(there.exchange(&domain, None), Exchange::Even));
    assert!(matches!(
        here.exchange(&domain, None),
        Exchange::Arrived { .. }
    ));
    assert_eq!(title(&here.live), "Read again there");
    assert_eq!(there.live.nodes().count(), 2);
    assert!(here.live.facets().get(&PAGE, &draft).is_some());

    here.live = titled(&here.live, "Here");
    there.live = titled(&there.live, "There");
    assert!(matches!(here.exchange(&domain, None), Exchange::Even));
    assert!(matches!(
        there.exchange(&domain, None),
        Exchange::Differs(1)
    ));
    assert_eq!(title(&there.live), "There", "nothing changes until asked");
    there.exchange(&domain, Some(Side::Ours));
    here.exchange(&domain, None);
    assert_eq!(
        (title(&here.live), title(&there.live)),
        ("There".into(), "There".into())
    );

    drop(domain);
    drop(first);
    let _second = embed(&resident, persona);
    let domain = attach(&resident);
    assert!(matches!(here.exchange(&domain, None), Exchange::Even));
    assert_eq!(there.look(&domain), 0);

    assert!(here.manifests.move_to_trash(started).unwrap());
    assert_eq!(here.look(&domain), 0);
    assert!(matches!(there.exchange(&domain, None), Exchange::Trashed));
    assert_eq!(there.look(&domain), 0);
    assert!(there.folders.holds(there.id), "the other copy stays");
    assert!(here.manifests.restore_from_trash(started).unwrap());
    assert_eq!(here.look(&domain), 0);
    assert!(matches!(there.exchange(&domain, None), Exchange::Even));

    guest::a_draft_is_refused(&domain, &here.live);
    assert_eq!(files(&older_folder), before);
    let mut third = Device::new(root.join("third"));
    assert_eq!(third.look(&domain), 1, "a refused session is never listed");
    assert_eq!(title(&third.live), "There");
}
