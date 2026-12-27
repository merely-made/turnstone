//! Use actual Turnstone exports on two independently admitted Iroh sessions.
//! The guest receives only the approved body and never a private clip handle.
use crate::retained_clip::parts::{GuestClip, GuestScope};
use chirograph::document::{Index, Query, Target};
use graphshell_host::coop::{
    Contact, Owner, TERMS, network, now_ms,
    parts::{Action, Anchor, Approval, Mode, Permissions, Selection, Terms},
};
use identity::{IdentityProvider, InMemoryProvider};
use incipit_session::{IncipitSession, IncipitSessions};
use mere::model::author::Author;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

pub(crate) fn delivered(selection: &Selection, mode: Mode) -> (Selection, GuestClip) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .unwrap();
    let backend = muniment::MemoryBackend::new();
    let sessions = pandect::MereSessions::<_, kernel::graph::Graph>::new(backend.clone());
    let mut graph = sessions.begin(Author::person("owner"), None);
    runtime.block_on(graph.flush(SystemTime::now())).unwrap();
    let graph_id = graph.id();
    drop(graph);
    // Unique device keys keep parallel fixtures from colliding on a carrier.
    let party = || {
        let mut seed = [0u8; 32];
        for block in seed.chunks_mut(16) {
            block.copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        }
        InMemoryProvider::from_seed(seed)
    };
    let (signer, a, b) = (party(), party(), party());
    let root = signer.master_public_key().to_bytes();
    let author = a.master_public_key().to_bytes();
    let reader = b.master_public_key().to_bytes();
    let shared = Arc::new(Mutex::new(
        runtime
            .block_on(Owner::open(backend.clone(), graph_id, root))
            .unwrap(),
    ));
    let transport = runtime
        .block_on(network::bind_with_relays(
            &signer,
            &[],
            transport::BindIps::LOOPBACK,
        ))
        .unwrap();
    let card = runtime
        .block_on(network::card(&signer, graph_id, &transport))
        .unwrap();
    let mut host = network::host(shared.clone()).unwrap();
    let listener = runtime.spawn(async move {
        loop {
            match host.accept_one(&*transport, now_ms).await {
                Ok(Ok(session)) => {
                    tokio::spawn(async move {
                        let _ = session.finished().await;
                    });
                },
                Ok(Err(_)) => {},
                Err(_) => break,
            }
        }
    });
    let invite = |identity: &InMemoryProvider, editor: bool| {
        let contact = Contact::create(identity, &TERMS).unwrap();
        let person = contact.root();
        let mut owner = shared.lock().unwrap();
        let invite = runtime
            .block_on(owner.invite(&signer, contact, editor, now_ms() + 120_000))
            .unwrap();
        assert!(
            !owner
                .guest_data(invite.guest.peer())
                .unwrap()
                .parts()
                .unwrap()
                .permissions
                .retain
        );
        let permissions = Permissions {
            contribute: editor,
            point: true,
            retain: true,
            export: true,
            ..Default::default()
        };
        runtime
            .block_on(owner.set_permissions(&signer, person, permissions))
            .unwrap();
        invite
    };
    let mut writer = network::Guest::connect(&runtime, &a, invite(&a, true), card.clone()).unwrap();
    let data = writer.data.as_ref().unwrap();
    let terms = Terms {
        mode,
        point: true,
        retain: true,
        export: false,
    };
    let preview = data
        .preview(selection.clone(), terms, [author, root].into(), None)
        .unwrap();
    assert_eq!(&preview.publication().selection, selection);
    let key = preview.publication().key;
    let command = preview.confirm(data).unwrap();
    writer.parts(command.clone()).unwrap();
    writer.parts(command).unwrap();
    let late = invite(&b, false);
    let mut guest = network::Guest::connect(&runtime, &b, late.clone(), card.clone()).unwrap();
    assert!(
        guest
            .data
            .as_ref()
            .unwrap()
            .parts()
            .unwrap()
            .items
            .is_empty()
    );
    assert!(guest.read_parts(key).is_err());
    writer.refresh().unwrap();
    let approve = writer
        .data
        .as_ref()
        .unwrap()
        .part_command(Action::Approve(vec![Approval {
            key,
            person: reader,
            allow: true,
        }]))
        .unwrap();
    writer.parts(approve).unwrap();
    guest.refresh().unwrap();
    let selected = guest.read_parts(key).unwrap();
    assert_eq!(&selected, selection);
    let current = guest.data.as_ref().unwrap();
    let view = current.parts().unwrap();
    assert_eq!(view.items.len(), 1);
    let item = view.item(key).unwrap();
    assert_eq!(item.contributor, author);
    assert_eq!(item.credit, selection.credit);
    assert!(item.audience.is_none());
    assert!(view.can_retain(key) && view.can_point(key) && !view.can_export(key));
    assert!(!serde_json::to_string(current).unwrap().contains("PRIVATE"));
    let index = Index::new(&selected.reading).unwrap();
    let search = Query {
        text: Some("PRIVATE".into()),
        all: true,
        ..Default::default()
    };
    assert!(index.page(&search, None, 1, 200).unwrap().items.is_empty());
    let target = |id: &str| Anchor {
        key,
        target: Target::part(&selected.reading.edition, id),
    };
    let point = |id: &str| Action::Point {
        anchor: target(id),
        expires: now_ms() + 30_000,
    };
    let send = |guest: &mut network::Guest, action| {
        let command = guest.data.as_ref().unwrap().part_command(action).unwrap();
        guest.parts(command)
    };
    assert!(send(&mut guest, point("PRIVATE_SIBLING")).is_err());
    assert!(send(&mut guest, Action::Authorize { key, export: true }).is_err());
    send(&mut guest, Action::Authorize { key, export: false }).unwrap();
    writer.refresh().unwrap();
    assert!(
        writer
            .data
            .as_ref()
            .unwrap()
            .parts()
            .unwrap()
            .points
            .is_empty()
    );
    let first = &selected.reading.roots[0];
    send(&mut guest, point(first)).unwrap();
    writer.refresh().unwrap();
    let points = &writer.data.as_ref().unwrap().parts().unwrap().points;
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].anchor, target(first));
    assert_eq!(points[0].actor, reader);
    drop(guest);
    drop(writer);
    let deadline = std::time::Instant::now() + Duration::from_secs(6);
    loop {
        let data = shared.lock().unwrap().owner_data();
        let v = data.parts().unwrap();
        if v.points.is_empty() && v.item(key).unwrap().available == (mode == Mode::Deposit) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "Contributor lease or presence outlived its transport"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    // Reopen the authoritative record with the producer stopped. Deposits
    // remain independently readable; Live retains only the approved reference.
    let reopened = runtime
        .block_on(Owner::open(backend, graph_id, root))
        .unwrap();
    *shared.lock().unwrap() = reopened;
    let mut guest = network::Guest::connect(&runtime, &b, late.clone(), card).unwrap();
    let restored = guest.data.as_ref().unwrap().parts().unwrap();
    assert!(restored.points.is_empty());
    assert_eq!(restored.items.len(), 1);
    assert_eq!(restored.item(key).unwrap().available, mode == Mode::Deposit);
    match mode {
        Mode::Live => assert!(guest.read_parts(key).is_err()),
        Mode::Deposit => assert_eq!(guest.read_parts(key).unwrap(), selected),
    }
    {
        let mut owner = shared.lock().unwrap();
        runtime
            .block_on(owner.revoke_guest(&signer, reader))
            .unwrap();
    }
    assert!(guest.refresh().is_err());
    assert!(guest.data.is_none());
    listener.abort();
    (
        selected,
        GuestClip {
            scope: GuestScope {
                graph: *graph_id.as_uuid(),
                owner: root,
                recipient: reader,
            },
            key,
        },
    )
}
