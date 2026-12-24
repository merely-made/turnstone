use super::*;
use dramatis_resident::custody_host::ResidentCustody;
use identity::ProfileId;
use mere_resident::pairing::{PairOutcome, pair_device_with_prekey, pairing_facts};
use mere_resident::personal_sync::personal_graph_id;
use mere_resident::settings::{default_app_dir, settings_path};
use mere_resident::sync::listed_device::ListedCustody;
use std::time::Instant;

const NAMES: [&str; 2] = ["desk", "laptop"];
const GRAPH: &str = "browsing-test";
const KEYED: Duration = Duration::from_secs(20);
const PATIENCE: Duration = Duration::from_secs(120);

/// One of a person's computers. Both share this process's app folder, and with it one cache of
/// fetched clips, which only one of them can have open at a time.
struct Machine {
    name: &'static str,
    resident: Resident,
    persona: PersonaId,
    device: Device,
    running: Option<(Attached, Embedded)>,
}

impl Machine {
    fn new(root: &Path, name: &'static str) -> Self {
        let own = root.join(format!("{name}-{}", std::process::id()));
        let resident = resident(&own);
        std::fs::create_dir_all(&resident.shared_root).unwrap();
        let persona = test_custody::start_wallet(&resident.shared_root, SEED, name).unwrap();
        guest::install(&resident.shared_root, persona);
        let settings = settings_path(&default_app_dir(), &ProfileId(name.into()));
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let written = serde_json::json!({
            "device_label": name,
            "content": { "root": own.join("content") },
            "sync": {
                "graph": GRAPH,
                "store_path": own.join("personal.redb"),
                "encrypted": name == NAMES[0],
            },
        });
        std::fs::write(settings, written.to_string()).unwrap();
        Self {
            name,
            resident,
            persona,
            device: Device::new(own.join("app")),
            running: None,
        }
    }

    fn custody(&self) -> Arc<dyn ResidentCustody> {
        let custody = test_custody::in_memory(self.name, "Synthetic reader", SEED);
        custody.name_device(Some(self.name.into()));
        custody
    }

    fn enroll(&self, second: &Self) {
        let held = [self, second].map(|machine| (machine.custody(), &machine.resident.shared_root));
        let devices = [0, 1].map(|n| (&held[n].0, held[n].1.as_path()));
        let master = identity::Ed25519Keypair::from_seed(SEED);
        test_custody::enroll_second(&master, devices, personal_graph_id(GRAPH)).unwrap();
    }

    fn pair(&self, other: &Self) {
        let listed = ListedCustody {
            custody: other.custody(),
            wallet: other.resident.shared_root.clone(),
        };
        let profile = |machine: &Self| ProfileId(machine.name.into());
        let app = default_app_dir();
        let facts = pairing_facts(&listed, &app, &profile(other), Some(&app.join("data")))
            .unwrap()
            .unwrap();
        let paired = pair_device_with_prekey(
            &app,
            &profile(self),
            facts.node_id,
            Some(facts.root),
            other.name,
            1,
            Some(facts.prekey),
        );
        assert!(matches!(paired.unwrap(), PairOutcome::Added { .. }));
    }

    fn start(&mut self) {
        let embedded = embed(&self.resident, self.name, self.persona);
        self.running = Some((attach(&self.resident), embedded));
    }

    fn stop(&mut self) {
        let (domain, embedded) = self.running.take().unwrap();
        drop(domain);
        drop(embedded);
    }

    fn look(&mut self) -> usize {
        self.device.look(&self.running.as_ref().unwrap().0)
    }

    fn save(&mut self, choice: Option<Side>) -> Exchange {
        self.device
            .exchange(&self.running.as_ref().unwrap().0, choice)
    }

    fn pages(&self) -> std::collections::BTreeSet<uuid::Uuid> {
        self.device.live.nodes().map(|(_, node)| node.id).collect()
    }
}

fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < PATIENCE, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(250));
    }
    eprintln!("{what}: {:?}", started.elapsed());
}

fn agree(what: &str, desk: &mut Machine, laptop: &mut Machine) {
    eventually(what, || {
        let even = [&mut *desk, &mut *laptop].map(|machine| {
            let ended = machine.save(None);
            if matches!(ended, Exchange::Differs(_)) {
                machine.save(Some(Side::Ours));
            }
            matches!(ended, Exchange::Even)
        });
        let titles = (title(&desk.device.live), title(&laptop.device.live));
        even == [true; 2] && desk.pages() == laptop.pages() && titles.0 == titles.1
    });
}

#[test]
fn a_session_edited_on_two_devices_ends_the_same_on_each() {
    in_its_own_process("shared_sessions::tests::two_devices::two_devices_child");
}

#[test]
#[ignore = "launched in its own process with its own directories by the test above"]
fn two_devices_child() {
    let root = PathBuf::from(std::env::var_os(ROOT).expect("the parent's directory"));
    let [mut desk, mut laptop] = NAMES.map(|name| Machine::new(&root, name));
    desk.enroll(&laptop);
    desk.start();
    let started = desk.device.id;
    desk.device.listed(started);
    desk.device.copies.start(started).unwrap();
    desk.device.live = page(&Graph::new(), PAGE);
    desk.save(None);
    desk.pair(&laptop);
    laptop.pair(&desk);
    laptop.start();
    std::thread::sleep(KEYED);
    assert_eq!(
        laptop.look(),
        0,
        "its store stays its own until it holds the key"
    );
    laptop.stop();
    laptop.start();
    eventually("the session reaches the laptop", || laptop.look() == 1);
    assert_eq!(laptop.pages(), desk.pages());

    let added = |n: u128| uuid::Uuid::from_u128(n);
    for n in 10..13 {
        desk.device.live = page(&desk.device.live, added(n));
        laptop.device.live = page(&laptop.device.live, added(n + 10));
        desk.save(None);
        laptop.save(None);
    }
    agree("edits made together", &mut desk, &mut laptop);
    assert_eq!(desk.pages().len(), 7);

    laptop.stop();
    desk.device.live = titled(&page(&desk.device.live, added(30)), "At the desk");
    desk.save(None);
    desk.stop();
    laptop.start();
    laptop.device.live = titled(&page(&laptop.device.live, added(31)), "On the train");
    laptop.save(None);
    assert!(!laptop.pages().contains(&added(30)), "they were apart");
    desk.start();
    agree("edits made apart", &mut desk, &mut laptop);
    assert_eq!(desk.pages().len(), 9);
    let kept = title(&desk.device.live);
    assert!(["At the desk", "On the train"].contains(&kept.as_str()));

    let id = eidetic::ManifestId::from_hash(eidetic::Hash::of(b"the clip"));
    let packed = vec![7; 300_000];
    let clip = store_kept(&desk.running.as_ref().unwrap().0, packed.clone(), 6).unwrap();
    desk.device.clips.insert(id.0.to_hex(), clip);
    desk.save(None);
    desk.stop();
    desk.start();
    eventually("a clip reaches the laptop", || {
        laptop.save(None);
        let domain = &laptop.running.as_ref().unwrap().0;
        fetch_clip(domain, &laptop.device.copies, laptop.device.id, id)
            .is_ok_and(|arrived| arrived == packed)
    });
}
