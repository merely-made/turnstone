use super::clips::{fetch_clip, store_kept};
use super::sources::{Sources, fetch as fetch_source};
use super::*;
use crate::identity::{CUSTODY_APP, app_declaration};
use crate::session::manifest_store::ManifestStore;
use browsing::records::Removed;
use browsing::{Browsing, DOMAIN, VOCABULARY};
use domain_store::{Attached, DomainUse, Embedded, Resident, SESSION};
use identity::PersonaId;
use kernel::graph::CapturedDelta;
use mere_resident::embedded_reservoir::{ReservoirAttachment, ReservoirAttachmentOptions};
use mere_resident::test_custody;
use ostiary::app_admission::AppId;
use pandect::GraphSessionManifest;
use std::path::Path;
use std::process::Command as Process;
use std::time::Duration;

mod guest;
mod two_devices;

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

fn embed(resident: &Resident, profile: &str, persona: PersonaId) -> Embedded {
    let custody = test_custody::in_memory(profile, "Synthetic reader", SEED);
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

fn syncing() {
    use mere_resident::settings::{default_app_dir, settings_path};
    let settings = settings_path(&default_app_dir(), &identity::ProfileId("browsing".into()));
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(
        settings,
        r#"{"device_label":"test","sync":{"graph":"browsing-test","encrypted":true}}"#,
    )
    .unwrap();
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
    bin: Option<Bin>,
    clips: BTreeMap<String, Kept>,
    sources: BTreeMap<String, Kept>,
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
            bin: Some(Bin::new()),
            clips: BTreeMap::new(),
            sources: BTreeMap::new(),
            root,
        }
    }

    fn listed(&mut self, id: SessionId) {
        let graph = pandect::GraphId::new();
        self.manifests.insert(GraphSessionManifest::new(id, graph));
        self.manifests.flush_dirty().unwrap();
    }

    fn look(&mut self, domain: &Attached) -> usize {
        let found = reconcile(
            domain,
            &self.copies,
            &self.folders,
            domain.location().unwrap(),
        )
        .unwrap();
        for Found { id, .. } in &found {
            self.id = *id;
            self.listed(*id);
            let directory = crate::session::session_dir(&self.root, *id);
            let input = crate::session::try_load_session_graph_locked(&directory).unwrap();
            self.live = input.unwrap().graph;
        }
        found.len()
    }

    fn outgoing(&self) -> Outgoing {
        Outgoing {
            local: self.id,
            graph: Arc::new(self.live.clone()),
            session: Session {
                name: Some("Trip".into()),
                created_at_ms: 1,
                changed_at_ms: 1,
                parent: None,
            },
            bin: self.bin.clone(),
            clips: self.clips.clone(),
            sources: self.sources.clone(),
        }
    }

    fn exchange(&mut self, domain: &Attached, choice: Option<Side>) -> Exchange {
        let out = self.outgoing();
        let ended = super::exchange(domain, &self.copies, &out, choice).unwrap();
        if let Exchange::Arrived { sent, now } = &ended {
            take_in(&mut self.live, sent, now).unwrap();
            let change = bin_changed(sent, now).unwrap();
            if let Some(bin) = &mut self.bin {
                bin.retain(|page, _| !change.gone.contains(page));
                bin.extend(held_bin(&change.added));
            }
            let next = self.exchange(domain, None);
            assert!(matches!(next, Exchange::Even), "the next save settles it");
        }
        ended
    }
}

fn bins_and_clips(domain: &Attached, here: &mut Device, there: &mut Device) {
    let removed = Removed {
        url: "https://gone.test/".into(),
        title: None,
        tags: Vec::new(),
        changed_at_ms: 5,
        nested: None,
        facets: Some(serde_json::json!({ "web.form_draft": "secret", "note.body": "kept" })),
    };
    let page = uuid::Uuid::from_u128(9);
    here.bin.as_mut().unwrap().insert(page, removed);
    here.exchange(domain, None);
    let seen = there.bin.take();
    let blind = there.exchange(domain, None);
    assert!(
        matches!(blind, Exchange::Even),
        "a bin not read yet says nothing"
    );
    there.bin = seen;
    there.exchange(domain, None);
    let arrived = &there.bin.as_ref().unwrap()[&page];
    assert_eq!(
        arrived.facets,
        Some(serde_json::json!({ "note.body": "kept" }))
    );
    there.bin = Some(Bin::new());
    assert!(matches!(there.exchange(domain, None), Exchange::Even));
    here.exchange(domain, None);
    assert!(
        here.bin.as_ref().unwrap().is_empty(),
        "emptied there, empty here"
    );

    let id = eidetic::ManifestId::from_hash(eidetic::Hash::of(b"the clip"));
    let packed = vec![7; 300_000];
    let wanted = |device: &Device| fetch_clip(domain, &device.copies, device.id, id);
    assert!(wanted(there).unwrap_err().contains("not shared it yet"));
    let kept = store_kept(domain, packed.clone(), 6).unwrap();
    here.clips.insert(id.0.to_hex(), kept);
    assert!(matches!(here.exchange(domain, None), Exchange::Even));
    assert!(matches!(there.exchange(domain, None), Exchange::Even));
    assert_eq!(wanted(there).unwrap(), packed);
}

fn saved_sources(domain: &Attached, here: &mut Device, there: &mut Device) {
    let mut device = [0, 1].map(|_| Sources::trying_every(Duration::ZERO));
    let [ours, theirs] = &mut device;
    let named = |byte: u8| {
        let id = eidetic::ManifestId::of_blob(&[byte]);
        format!("{}{id}", eidetic::capture::sealed::SEALED_TAG)
    };
    let facet = crate::source_capture::SOURCE_CAPTURE_REFERENCES_FACET;
    let references = serde_json::json!([named(1), named(2), "blake3:an-older-kind"]);
    here.live = faceted(&here.live, facet, references);
    here.exchange(domain, None);
    there.exchange(domain, None);
    let outstanding = |sources: &mut Sources, device: &mut Device| {
        device.sources = sources.kept_in(device.id);
        device.exchange(domain, None);
        let out = device.outgoing();
        let (_, held) = device
            .copies
            .load(device.id)
            .unwrap()
            .unwrap()
            .held
            .unwrap();
        let left = sources.outstanding(&out, &held).unwrap();
        left.map(|left| (left.unshared.len(), left.shared))
    };
    assert_eq!(outstanding(ours, here), Some((2, vec![])));
    assert_eq!(outstanding(theirs, there), Some((2, vec![])));
    assert!(theirs.due());
    let wanted = |device: &Device| fetch_source(domain, &device.copies, device.id, &named(1));
    assert!(wanted(there).unwrap_err().contains("not shared it yet"));

    let packed = vec![9; 300_000];
    let kept = store_kept(domain, packed.clone(), 7).unwrap();
    ours.stored(here.id, named(1), kept);
    assert_eq!(outstanding(ours, here), Some((1, vec![])));
    assert_eq!(outstanding(theirs, there), Some((1, vec![named(1)])));
    assert_eq!(wanted(there).unwrap(), packed);
    for annotation in [named(1), named(2)] {
        theirs.settle(there.id, annotation);
    }
    assert_eq!(outstanding(theirs, there), None);
    assert!(!theirs.due());
}

#[cfg(feature = "authoring")]
pub(crate) fn selection_resident() -> Embedded {
    let root = PathBuf::from(std::env::var_os(ROOT).expect("the parent's directory"));
    let resident = resident(&root);
    assert_eq!(
        ostiary::app_admission::configured_app_endpoint(),
        resident.endpoint
    );
    let persona =
        test_custody::start_wallet(&resident.shared_root, SEED, "Synthetic reader").unwrap();
    embed(&resident, "browsing", persona)
}

pub(crate) fn in_its_own_process(child: &str) {
    let root = tempfile::tempdir().unwrap();
    let output = Process::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "--nocapture", child])
        .env(ROOT, root.path())
        .env(
            ostiary::app_admission::APP_ENDPOINT_ENV,
            resident(root.path()).endpoint,
        )
        .env("MERE_ROOT", root.path().join("settings"))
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
fn a_session_follows_a_person_and_older_folders_are_untouched() {
    in_its_own_process("shared_sessions::tests::embedded_child");
}

#[test]
#[ignore = "launched in its own process with its own directories by the test above"]
fn embedded_child() {
    let root = PathBuf::from(std::env::var_os(ROOT).expect("the parent's directory"));
    let resident = resident(&root);
    let persona =
        test_custody::start_wallet(&resident.shared_root, SEED, "Synthetic reader").unwrap();
    guest::install(&resident.shared_root, persona);
    syncing();
    let first = embed(&resident, "browsing", persona);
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

    bins_and_clips(&domain, &mut here, &mut there);
    saved_sources(&domain, &mut here, &mut there);

    drop(domain);
    drop(first);
    let _second = embed(&resident, "browsing", persona);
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
