// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! One publisher and two readers, with no shared store or custody. The harness
//! transfers only the named protocol artifacts; Gemot authority travels over
//! the production Place lanes.
use super::*;
use crate::place::version::{
    KeptVersionAction, KeptVersionResult, KeptVersionScope, review_destination,
};
use crate::place::worker::version_store::StoredVersion;
use crate::place::worker::version_transfer::Transfer;
use crate::place::worker::version_wire::{self, AuthorityCut, Delivery, Offer};
use knot_document::{
    DocumentCheckpointHooks, KnotDocumentCheckpointBaselineV1, KnotDocumentCheckpointSourceV1,
};
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

const BASE: &[u8] = b"accepted baseline";
const DRAFT: &[u8] = b"# Physical version custody fixture\r\n";
const ROLES: [&str; 2] = ["survivor", "removed"];
const DEADLINE: Duration = Duration::from_secs(120);

#[test]
#[ignore = "physical receipt: run scripts/qualify-place-version-fleet.py with one pinned Linux test binary"]
fn kept_version_exchange_on_explicit_lan() {
    let root = PathBuf::from(std::env::var_os("TURNSTONE_PHYSICAL_VERSION_ROOT").unwrap());
    let role = std::env::var("TURNSTONE_PHYSICAL_VERSION_ROLE").unwrap();
    assert!(root.is_absolute() && root.join("in").is_dir() && root.join("out").is_dir());
    let state = tempfile::tempdir_in(&root).unwrap();
    let mailbox = Mailbox {
        root,
        state: state.path(),
        local: std::env::var("TURNSTONE_PHYSICAL_VERSION_LAN")
            .unwrap()
            .parse()
            .unwrap(),
        peer: std::env::var("TURNSTONE_PHYSICAL_VERSION_PEER")
            .unwrap()
            .parse()
            .unwrap(),
    };
    match role.as_str() {
        "publisher" => publisher(&mailbox),
        "readers" => readers(&mailbox),
        _ => panic!("expected publisher or readers"),
    }
}

struct Mailbox<'a> {
    root: PathBuf,
    state: &'a Path,
    local: Ipv4Addr,
    peer: Ipv4Addr,
}

impl Mailbox<'_> {
    fn incoming(&self, name: &str) -> PathBuf {
        let path = self.root.join("in").join(name);
        wait_until(name, || path.is_file().then_some(()));
        path
    }

    fn outgoing(&self, name: &str) -> PathBuf {
        self.root.join("out").join(name)
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        use std::io::Write;
        let mut file = tempfile::NamedTempFile::new_in(self.root.join("out")).unwrap();
        file.write_all(bytes).unwrap();
        file.persist_noclobber(self.outgoing(name)).unwrap();
    }

    fn read_json<T: serde::de::DeserializeOwned>(&self, name: &str) -> T {
        serde_json::from_slice(&std::fs::read(self.incoming(name)).unwrap()).unwrap()
    }

    fn write_json(&self, name: &str, value: &impl serde::Serialize) {
        self.write(name, &serde_json::to_vec(value).unwrap());
    }
}

fn wait_until<T>(label: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + DEADLINE;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(
            Instant::now() < until,
            "physical version timed out: {label}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn ephemeral_identity() -> Arc<RootIdentity> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).unwrap();
    Arc::new(RootIdentity::from_seed(seed))
}

fn publisher(boxes: &Mailbox<'_>) {
    let home = boxes.state.join("publisher");
    let publisher = ephemeral_identity();
    let settings = PlaceWorkerSettings::default();
    let clock = settings.authority_clock.now_ms();
    let binding = found_place(
        &home,
        &shared(&publisher),
        "Physical kept copies",
        &settings,
    )
    .unwrap();
    let (mut open, _) = open_cached_place(&home, &binding, &shared(&publisher), &settings).unwrap();
    boxes.write_json("binding.json", &binding);
    let mut people = Vec::new();
    for role in ROLES {
        let invite = admit_physical_reader(boxes, role, &mut open, &publisher, clock);
        people.push(invite.0);
        boxes.write_json(&format!("{role}.invite"), &invite.1);
    }
    let [survivor, removed]: [[u8; 32]; 2] = people.try_into().unwrap();
    let ordinary_group = open.group.session.to_bytes().unwrap();
    let lanes = crate::place::lanes::join_live_on_lan(
        &open,
        &binding,
        publisher.as_ref(),
        &[],
        boxes.local,
        boxes.peer,
    )
    .unwrap();
    let (tickets, _) = lanes.rendezvous();
    assert!(
        !tickets.is_empty(),
        "the publisher needs a direct LAN ticket"
    );
    open.lanes = Some(lanes);
    boxes.write_json("tickets.json", &tickets);
    boxes.incoming("readers.joined");
    let tx = Transfer {
        open: &open,
        identity: publisher.as_ref(),
        now_ms: clock,
    };
    let bridge = crate::document_versions::recovery_tests::connected_bridge(&home);
    let selected = retain_fixture(&bridge, &home);
    let copies = [survivor, removed].map(|person| {
        let destination = review_destination(binding.moot, person);
        let (_, guard) = bridge.preview_group(&selected, &destination).unwrap();
        bridge.group_copy(&selected, &destination, &guard).unwrap()
    });
    let scope = KeptVersionScope {
        moot: binding.moot,
        version: copies[0].0,
        capture: copies[0].1,
    };
    assert_eq!((scope.version, scope.capture), (copies[1].0, copies[1].1));
    assert_ne!(scope.group_id(), binding.moot.0);
    assert!(
        tx.offer(scope, removed, &boxes.outgoing("unauthorized.offer"))
            .is_err()
    );
    for (index, person) in [tx.local(), survivor, removed].into_iter().enumerate() {
        let expected = tx.snapshot(scope).unwrap().governance.revision;
        tx.execute(KeptVersionAction::Grant {
            scope,
            person,
            expected,
            lifetime_ms: None,
        })
        .unwrap();
        let cut = AuthorityCut::current(&tx.snapshot(scope).unwrap()).unwrap();
        boxes.write_json(&format!("grant-{index}.cut"), &(scope, cut));
        boxes.incoming(&format!("grant-{index}.observed"));
    }
    for (role, person) in ROLES.into_iter().zip([survivor, removed]) {
        tx.offer(scope, person, &boxes.outgoing(&format!("{role}.offer")))
            .unwrap();
    }
    for ((role, person), (_, _, clear)) in ROLES.into_iter().zip([survivor, removed]).zip(copies) {
        let prekey = boxes.incoming(&format!("{role}.version-prekey"));
        tx.share(
            scope,
            person,
            &clear,
            &prekey,
            &boxes.outgoing(&format!("{role}.delivery")),
        )
        .unwrap();
    }
    let old_receipt = boxes.incoming("survivor.initial-receipt");
    boxes.incoming("readers.opened");
    let original = held(&tx, scope).ciphertext.unwrap();
    assert!(open.group.session.open(&original).is_err());
    bridge.release_version(&selected).unwrap();
    let destination = review_destination(binding.moot, removed);
    assert!(bridge.preview_group(&selected, &destination).is_err());
    let KeptVersionResult::WithdrawalReview {
        scope: located,
        person,
        expected,
    } = tx
        .execute(KeptVersionAction::ReviewOfferedWithdrawal {
            offer: boxes.outgoing("removed.offer"),
            person: removed,
        })
        .unwrap()
    else {
        panic!("the signed offer must locate the released version");
    };
    assert_eq!((located, person), (scope, removed));
    let replacements = boxes.state.join("replacements");
    tx.execute(KeptVersionAction::Revoke {
        scope,
        person,
        expected,
        destination: replacements.clone(),
    })
    .unwrap();
    let pending = held(&tx, scope);
    assert_eq!((pending.awaiting.len(), pending.retired.len()), (1, 1));
    assert!(pending.session().unwrap().open(&original).is_ok());
    assert_eq!(open.group.session.to_bytes().unwrap(), ordinary_group);
    assert!(tx.acknowledge(&old_receipt).is_err());
    let mut files = std::fs::read_dir(replacements).unwrap();
    let replacement = files.next().unwrap().unwrap().path();
    assert!(files.next().is_none());
    let (_, delivery) = version_wire::read::<Delivery>(&replacement).unwrap();
    assert_eq!(delivery.person, survivor);
    assert_ne!(delivery.ciphertext.epoch, original.epoch);
    eprintln!(
        "publisher: old scoped copy and keys held; stale receipt refused; ordinary group unchanged"
    );
    boxes.write("survivor.replacement", &std::fs::read(replacement).unwrap());
    tx.acknowledge(&boxes.incoming("survivor.replacement-receipt"))
        .unwrap();
    let retired = held(&tx, scope);
    assert!(retired.awaiting.is_empty() && retired.retired.is_empty());
    let keys = retired.session().unwrap();
    assert_eq!(keys.epoch_count(), 1);
    assert!(keys.open(&original).is_err());
    eprintln!("publisher: remote receipt verified; old scoped keys retired");
    boxes.write("publisher.complete", b"ok");
}

fn readers(boxes: &Mailbox<'_>) {
    let binding: PlaceBindingV1 = boxes.read_json("binding.json");
    let settings = PlaceWorkerSettings::default();
    let identities = ROLES.map(|_| ephemeral_identity());
    for (role, identity) in ROLES.into_iter().zip(&identities) {
        let home = boxes.state.join(role);
        std::fs::create_dir(&home).unwrap();
        let prekey = prepare_group_identity(&home, identity.as_ref(), binding.moot.0).unwrap();
        boxes.write(&format!("{role}.place-prekey"), &prekey);
    }
    let tickets: Vec<String> = boxes.read_json("tickets.json");
    let opens = [0, 1].map(|i| {
        let role = ROLES[i];
        let identity = &identities[i];
        let home = boxes.state.join(role);
        let invite: PlaceInviteV1 = boxes.read_json(&format!("{role}.invite"));
        admit_invitation(&home, &invite, identity.as_ref(), &settings).unwrap();
        let (mut open, _) =
            open_cached_place(&home, &binding, &shared(identity), &settings).unwrap();
        let lanes = crate::place::lanes::join_live_on_lan(
            &open,
            &binding,
            identity.as_ref(),
            &tickets,
            boxes.local,
            boxes.peer,
        )
        .unwrap();
        wait_until("connected LAN graph, group, and authority lanes", || {
            lanes
                .sync_snapshot()
                .iter()
                .all(|lane| lane.sync_rounds > 0 && !lane.syncing)
                .then_some(())
        });
        open.lanes = Some(lanes);
        open
    });
    boxes.write("readers.joined", b"ok");
    let [survivor, removed] = [0, 1].map(|i| Transfer {
        open: &opens[i],
        identity: identities[i].as_ref(),
        now_ms: settings.authority_clock.now_ms(),
    });
    for index in 0..3 {
        let (scope, cut): (KeptVersionScope, AuthorityCut) =
            boxes.read_json(&format!("grant-{index}.cut"));
        for reader in [&survivor, &removed] {
            await_cut(reader, scope, &cut);
        }
        boxes.write(&format!("grant-{index}.observed"), b"ok");
    }
    let scopes = [0, 1].map(|i| {
        let role = ROLES[i];
        let reader = [&survivor, &removed][i];
        let offer_path = boxes.incoming(&format!("{role}.offer"));
        let (publisher, offer) = version_wire::read::<Offer>(&offer_path).unwrap();
        wait_for_cut(reader, offer.scope, publisher, &offer.authority);
        reader
            .prepare_reader(
                &offer_path,
                &boxes.outgoing(&format!("{role}.version-prekey")),
            )
            .unwrap();
        offer.scope
    });
    assert_eq!(scopes[0], scopes[1]);
    let survivor_file = boxes.incoming("survivor.delivery");
    let removed_file = boxes.incoming("removed.delivery");
    assert!(survivor.receive(&removed_file, None).is_err());
    let (_, old_digest, historical) = survivor
        .receive(
            &survivor_file,
            Some(&boxes.outgoing("survivor.initial-receipt")),
        )
        .unwrap();
    assert_eq!(
        historical.working.parts[&historical.working.entry].bytes,
        DRAFT
    );
    let (_, _, same) = removed.receive(&removed_file, None).unwrap();
    assert_eq!(same, historical);
    survivor.validate_open(scopes[0], old_digest).unwrap();
    let old_reader_keys = held(&removed, scopes[1]).session().unwrap();
    eprintln!(
        "readers: exact copy verified by separate identities; wrong-recipient delivery refused"
    );
    boxes.write("readers.opened", b"ok");

    let path = boxes.incoming("survivor.replacement");
    let (publisher, new_copy) = version_wire::read::<Delivery>(&path).unwrap();
    wait_for_cut(&survivor, scopes[0], publisher, &new_copy.authority);
    await_cut(&removed, scopes[1], &new_copy.authority);
    assert!(survivor.validate_open(scopes[0], old_digest).is_err());
    assert!(removed.receive(&removed_file, None).is_err());
    assert!(removed.receive(&path, None).is_err());
    assert!(old_reader_keys.open(&new_copy.ciphertext).is_err());
    let (_, digest, replacement) = survivor
        .receive(&path, Some(&boxes.outgoing("survivor.replacement-receipt")))
        .unwrap();
    assert_eq!(replacement, historical);
    survivor.validate_open(scopes[0], digest).unwrap();
    eprintln!(
        "readers: live withdrawal arrived, stale view refused and old recipient key cannot open replacement"
    );
    boxes.incoming("publisher.complete");
}

fn wait_for_cut(
    reader: &Transfer<'_>,
    scope: KeptVersionScope,
    publisher: [u8; 32],
    expected: &AuthorityCut,
) {
    wait_until(
        "current signed Moot authority over the connected LAN",
        || {
            reader
                .current(scope, [publisher, reader.local()])
                .ok()
                .filter(|cut| cut == expected)
        },
    );
}

fn await_cut(reader: &Transfer<'_>, scope: KeptVersionScope, expected: &AuthorityCut) {
    wait_until(
        "the signed amendment arrives on the live Gemot lane",
        || {
            let snapshot = reader.snapshot(scope).unwrap();
            let cut = AuthorityCut::current(&snapshot).unwrap();
            (cut == *expected).then_some(())
        },
    );
}

fn held(actor: &Transfer<'_>, scope: KeptVersionScope) -> StoredVersion {
    StoredVersion::load(&actor.open.directory, actor.identity, scope)
        .unwrap()
        .unwrap()
}

fn admit_physical_reader(
    boxes: &Mailbox<'_>,
    role: &str,
    open: &mut OpenPlace,
    publisher: &RootIdentity,
    now_ms: u64,
) -> ([u8; 32], PlaceInviteV1) {
    let prekey = std::fs::read(boxes.incoming(&format!("{role}.place-prekey"))).unwrap();
    let person = GroupPrekeyBundle::from_bytes(&prekey)
        .unwrap()
        .personae_root()
        .unwrap();
    admit_member(
        &open.moot,
        &open.binding,
        publisher,
        person,
        Reader,
        now_ms,
        None,
        false,
    )
    .unwrap();
    let (invite, _) = author_invitation_with(
        &open.moot,
        &mut open.group,
        &open.directory,
        &open.binding,
        publisher,
        &prekey,
        now_ms + 5 * 60_000,
        Vec::new(),
        None,
    )
    .unwrap();
    (person, invite)
}

fn retain_fixture(bridge: &crate::document_versions::Bridge, home: &Path) -> String {
    let path = home.join("fixture.djot");
    std::fs::write(&path, BASE).unwrap();
    let source = KnotDocumentCheckpointSourceV1 {
        address: url::Url::from_file_path(&path).unwrap().into(),
        format: knot_document::DocumentFormat::Djot,
        working: DRAFT.to_vec(),
        baseline: KnotDocumentCheckpointBaselineV1::Distinct(BASE.to_vec()),
        draft_facets: None,
        saved_facets: None,
        draft_facets_dirty: false,
        effects: Default::default(),
    };
    bridge.keep(&path, source, "manual").unwrap();
    wait_until(
        "synthetic version kept under the publisher's custody",
        || {
            bridge
                .versions(&path)
                .unwrap()
                .into_iter()
                .next()
                .map(|(id, _)| id)
        },
    )
}
