use super::*;

#[test]
fn a_writer_edits_the_document_its_founder_holds() {
    let joiner = Arc::new(InMemoryProvider::from_seed([0xc2; 32]));
    let founder = found_and_invite(
        "writer",
        0xc1,
        &joiner,
        crate::place::PlaceInviteAccess::Writer,
    );
    assert!(
        founder.invite.projection_grant.is_some(),
        "a writer invitation carries the projection grant"
    );
    founder.invite.validate().expect("and still validates");

    let lanes = joiner_lanes(&founder, &joiner);
    assert!(
        lanes.projection_snapshot().is_none(),
        "the joiner holds no vault, so it serves nothing"
    );
    let grant = crate::place::rendezvous::load_projection_grant(&founder.guest)
        .expect("admission stored the grant beside the rendezvous");

    let dialed = Instant::now();
    let (carrier, holder) =
        super::super::dial_holder(&lanes, &founder.ticket, &grant, &joiner, [21; 32])
            .expect("the founder admits this writer");
    let mut retained = RetainedEndpointSession::over(Box::new(carrier), viewing_profile())
        .expect("discover the holder endpoint");
    let session = retained.mount(0).expect("mount the projected vault");
    eprintln!(
        "writer: dialed holder {} and mounted in {} ms",
        hex_head(&holder.to_bytes()),
        dialed.elapsed().as_millis()
    );

    let (target, source, token, action) = retained
        .resolve_all(&session)
        .expect("resolve the projection")
        .into_iter()
        .find_map(|(target, presentation)| match presentation.content {
            ResolvedContent::EditableText(editable) if editable.address.ends_with("field.djot") => {
                Some((
                    target,
                    editable.source,
                    editable.base_token,
                    presentation.semantics.actions[0].clone(),
                ))
            },
            _ => None,
        })
        .expect("the holder disclosed its document as editable source");
    assert_eq!(source, "# Field\n", "the writer opened the holder document");

    let serving = founder_projection(&founder).expect("the founder still serves");
    assert_eq!(serving.live_sessions, 1, "one visitor is being served");
    assert_eq!(serving.refused, 0, "and nobody was turned away");

    let saved = retained
        .invoke(
            &session,
            target,
            &action,
            &chirograph::SaveTextV1 {
                base_token: token,
                source: "# Field\n\nThe writer was here.\n".into(),
            },
        )
        .expect("submit the save");
    assert_eq!(
        saved,
        chirograph::IntentResult::Accepted,
        "the holder took the writer edit"
    );
    assert_eq!(
        founder_projection(&founder)
            .expect("the founder still serves")
            .live_sessions,
        1,
        "the writer session survived its own save"
    );
    if let Err(error) = retained.close() {
        eprintln!("writer: close reported {error}");
    }

    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let serving = founder_projection(&founder).expect("the founder still serves");
        if serving.live_sessions == 0 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the served session never released its slot"
        );
        std::thread::sleep(Duration::from_millis(200));
    }

    assert_eq!(
        std::fs::read_to_string(&founder.document).unwrap(),
        "# Field\n\nThe writer was here.\n",
        "the holder own file is what changed; the writer holds no replica"
    );
    assert!(
        founder.vault.join("field.djot").exists(),
        "and it is still the same vault"
    );

    drop(lanes);
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    founder.worker.command(PlaceWorkerCommand::Release(ack_tx));
    let _ = ack_rx.recv_timeout(Duration::from_secs(30));
    let _ = std::fs::remove_dir_all(&founder.root);
}

#[test]
fn a_projection_session_nudges_the_founder_the_way_a_lane_arrival_does() {
    let joiner = Arc::new(InMemoryProvider::from_seed([0xf2; 32]));
    let founder = found_and_invite(
        "nudge",
        0xf1,
        &joiner,
        crate::place::PlaceInviteAccess::Writer,
    );
    let lanes = joiner_lanes(&founder, &joiner);
    let grant = crate::place::rendezvous::load_projection_grant(&founder.guest)
        .expect("admission stored the grant beside the rendezvous");

    let drained = settle(&founder, Duration::from_secs(3));
    eprintln!("nudge: {drained} updates drained before the visit");
    assert_eq!(
        founder_projection(&founder)
            .expect("the founder serves its vault")
            .live_sessions,
        0,
        "nobody has dialed yet"
    );
    settle(&founder, Duration::from_millis(500));

    let (carrier, _holder) =
        super::super::dial_holder(&lanes, &founder.ticket, &grant, &joiner, [31; 32])
            .expect("the founder admits this writer");
    let mut retained = RetainedEndpointSession::over(Box::new(carrier), viewing_profile())
        .expect("discover the holder endpoint");
    retained.mount(0).expect("mount the projected vault");

    let budget = super::super::WATCH_TICK * 8;
    let arrived = next_nudge(&founder, budget)
        .expect("an admitted projection session nudges the app like a lane arrival");
    eprintln!("nudge: arrival reported after {} ms", arrived.as_millis());
    let serving = founder_projection(&founder).expect("the founder still serves");
    assert_eq!(
        serving.live_sessions, 1,
        "and the snapshot says one visitor"
    );
    assert_eq!(serving.refused, 0, "nobody was turned away");

    settle(&founder, Duration::from_millis(500));
    if let Err(error) = retained.close() {
        eprintln!("nudge: close reported {error}");
    }
    let left = next_nudge(&founder, budget)
        .expect("a session that ENDS nudges too; a counter that only rises lies");
    eprintln!("nudge: departure reported after {} ms", left.as_millis());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let serving = founder_projection(&founder).expect("the founder still serves");
        if serving.live_sessions == 0 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the served session never released its slot"
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    drop(lanes);
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    founder.worker.command(PlaceWorkerCommand::Release(ack_tx));
    let _ = ack_rx.recv_timeout(Duration::from_secs(30));
    let _ = std::fs::remove_dir_all(&founder.root);
}

#[test]
fn a_visited_document_reports_unavailable_when_the_holder_dies_without_closing() {
    let joiner = Arc::new(InMemoryProvider::from_seed([0xf4; 32]));
    let founder = found_and_invite(
        "abrupt",
        0xf3,
        &joiner,
        crate::place::PlaceInviteAccess::Writer,
    );
    let holder_root = InMemoryProvider::from_seed([0xf3; 32])
        .master_public_key()
        .to_bytes();
    let address = crate::knot_authoring::place_held_address(&holder_root, "field.djot");

    let lanes = joiner_lanes(&founder, &joiner);
    let grant = crate::place::rendezvous::load_projection_grant(&founder.guest)
        .expect("admission stored the grant beside the rendezvous");
    let dial = super::super::holder_dial(&lanes, &founder.ticket, &grant, &joiner, [32; 32])
        .expect("the grant is spent on a leaf to this place-transport key");
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let hub = crate::knot_authoring::visit_holder(dial, wake)
        .expect("the founder admits this writer at the projection door");
    let probe = crate::knot_authoring::HubProbe::open(hub, &address)
        .expect("the visited document resolves by its place-held address");
    assert_eq!(probe.source(), "# Field\n");

    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    founder.worker.command(PlaceWorkerCommand::Abandon(ack_tx));
    ack_rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the founder's lanes were abandoned");
    let died = Instant::now();

    let bound = crate::knot_authoring::VISIT_LIVENESS_BUDGET + Duration::from_secs(9);
    let reason = probe
        .wait_for_unavailable(bound)
        .unwrap_or_else(|| panic!("no unavailable within {} s", bound.as_secs()));
    let noticed = died.elapsed();
    eprintln!(
        "abrupt: unavailable after {} ms with {reason}",
        noticed.as_millis()
    );
    assert!(
        noticed < Duration::from_secs(15),
        "the product promises under 15 s; took {} ms",
        noticed.as_millis()
    );

    drop(probe);
    drop(lanes);
    let _ = std::fs::remove_dir_all(&founder.root);
}

#[test]
fn a_visited_document_reports_unavailable_when_the_holder_goes_silent() {
    let joiner = Arc::new(InMemoryProvider::from_seed([0xf6; 32]));
    let founder = found_and_invite(
        "silent",
        0xf5,
        &joiner,
        crate::place::PlaceInviteAccess::Writer,
    );
    let holder_root = InMemoryProvider::from_seed([0xf5; 32])
        .master_public_key()
        .to_bytes();
    let address = crate::knot_authoring::place_held_address(&holder_root, "field.djot");

    let lanes = joiner_lanes(&founder, &joiner);
    let grant = crate::place::rendezvous::load_projection_grant(&founder.guest)
        .expect("admission stored the grant beside the rendezvous");
    let dial = super::super::holder_dial(&lanes, &founder.ticket, &grant, &joiner, [33; 32])
        .expect("the grant is spent on a leaf to this place-transport key");
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let hub = crate::knot_authoring::visit_holder(dial, wake)
        .expect("the founder admits this writer at the projection door");
    let probe = crate::knot_authoring::HubProbe::open(hub, &address)
        .expect("the visited document resolves by its place-held address");

    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    founder
        .worker
        .command(PlaceWorkerCommand::Freeze(Duration::from_secs(20), ack_tx));
    ack_rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the founder's lane runtime was parked");
    let froze = Instant::now();

    let bound = Duration::from_secs(15);
    let reason = probe
        .wait_for_unavailable(bound)
        .unwrap_or_else(|| panic!("no unavailable within {} s", bound.as_secs()));
    let noticed = froze.elapsed();
    eprintln!(
        "silent: unavailable after {} ms with {reason}",
        noticed.as_millis()
    );
    assert!(
        noticed < bound,
        "the product promises under 15 s; took {} ms",
        noticed.as_millis()
    );

    drop(probe);
    drop(lanes);
    let _ = std::fs::remove_dir_all(&founder.root);
}

#[test]
fn a_writer_invited_after_the_founder_is_already_live_is_admitted() {
    let tag = "late-invite";
    let seed = 0xc6u8;
    let root = std::env::temp_dir().join(format!(
        "turnstone-place-projection-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let host = root.join("host");
    let guest = root.join("guest");
    let vault = root.join("vault");
    for directory in [&host, &guest, &vault] {
        std::fs::create_dir_all(directory).unwrap();
    }
    std::fs::write(vault.join("field.djot"), "# Field\n").unwrap();

    let clocked = crate::place::worker::PlaceWorkerSettings {
        authority_clock: crate::place::worker::AuthorityClock::SystemTime,
        ..settings()
    };

    let founder = RootIdentity::from_seed([seed; 32]);
    let host_settings = crate::place::worker::PlaceWorkerSettings {
        knot_root: Some(vault.clone()),
        ..clocked.clone()
    };
    let (worker, updates) = spawn_place_worker(Arc::new(|| {}), Arc::new(founder), host_settings);
    let session = SessionId::new();
    worker.command(PlaceWorkerCommand::Found {
        session,
        generation: 1,
        directory: host.clone(),
        name: "Hearth".into(),
    });
    let (binding, ticket) = loop {
        match updates.recv_timeout(Duration::from_secs(60)) {
            Ok(Update::PlaceFounded {
                result: Ok((binding, snapshot)),
                ..
            }) => {
                let sync = snapshot.sync.expect("a founded place binds lanes");
                let projection = sync
                    .projection
                    .as_ref()
                    .expect("a founder with a vault serves it");
                assert_eq!(projection.live_sessions, 0, "nobody has dialed yet");
                break (binding, sync.local_rendezvous[0].clone());
            },
            Ok(Update::PlaceFounded {
                result: Err(error), ..
            }) => panic!("founding refused: {error}"),
            Ok(_) => continue,
            Err(error) => panic!("founding never answered: {error}"),
        }
    };

    std::thread::sleep(Duration::from_millis(75));

    let joiner = Arc::new(InMemoryProvider::from_seed([0xc7; 32]));
    let prekey = prepare_group_identity(&guest, &joiner, binding.moot.0).unwrap();
    worker.command(PlaceWorkerCommand::Invite {
        session,
        generation: 1,
        directory: host.clone(),
        prekey,
        access: crate::place::PlaceInviteAccess::Writer,
        lifetime_ms: None,
    });
    let invite = expect_invited(&updates, "the late writer invitation");
    assert!(
        invite.projection_grant.is_some(),
        "a writer invitation carries the projection grant"
    );
    invite.validate().expect("and still validates");

    crate::place::worker::admit_invitation(&guest, &invite, &joiner, &clocked)
        .expect("the joiner is admitted");
    let (open, _) = open_cached_place(&guest, &binding, &shared(&joiner), &clocked).unwrap();
    let lanes = super::super::join_live(
        &open,
        &binding,
        &joiner,
        std::slice::from_ref(&ticket),
        None,
        None,
    )
    .expect("the joiner binds its lanes");
    let grant = crate::place::rendezvous::load_projection_grant(&guest)
        .expect("admission stored the grant beside the rendezvous");

    let dialed = Instant::now();
    let (carrier, _holder) = super::super::dial_holder(&lanes, &ticket, &grant, &joiner, [24; 32])
        .expect(
            "the founder must admit this writer even though the grant postdates \
                 the moment the accept loop started waiting",
        );
    let mut retained = RetainedEndpointSession::over(Box::new(carrier), viewing_profile())
        .expect("discover the holder endpoint");
    retained.mount(0).expect("mount the projected vault");
    eprintln!(
        "late writer: dialed and mounted in {} ms",
        dialed.elapsed().as_millis()
    );

    let _ = retained.close();
    drop(lanes);
    let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
    worker.command(PlaceWorkerCommand::Release(ack_tx));
    let _ = ack_rx.recv_timeout(Duration::from_secs(30));
    let _ = std::fs::remove_dir_all(&root);
}
