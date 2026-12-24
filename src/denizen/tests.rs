use super::*;
use crate::action::{Action, Update};

#[test]
fn staged_installs_are_content_derived_and_reviewable() {
    let dir = std::env::temp_dir().join(format!("turnstone-denizen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("trail-keeper.lua");
    std::fs::write(&path, "mere.open('mere://kept')").unwrap();

    let a = stage_install(&path).unwrap();
    let b = stage_install(&path).unwrap();
    assert_eq!(a.subject, b.subject, "same source, same subject");
    assert_eq!(a.label, "trail-keeper");
    let review = review_line(&a);
    assert!(review.contains("grants:"), "the ask is visible: {review}");
    for ring in default_rings() {
        assert!(
            review.contains(ring.name()),
            "the ask names {}: {review}",
            ring.name()
        );
    }
    assert!(
        review.contains("own world"),
        "the ask names its scope: {review}"
    );
    assert!(
        review.ends_with("Confirm"),
        "the ask names its decision: {review}"
    );
    let mut app = App::test_stub();
    app.viewport = (1024.0, 320.0);
    app.pending_install = Some(a.clone());
    app.update(Action::OmnibarOpen { command: true });
    crate::chrome_view::tests::assert_install_review_layout(&app, &review);

    std::fs::write(&path, "mere.open('mere://other')").unwrap();
    let c = stage_install(&path).unwrap();
    assert_ne!(
        a.subject, c.subject,
        "a modified script is a different subject"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_deadband_is_strictly_parsed_and_named_in_review() {
    let source = "-- @deadband 5 1000\nmere.output(10)";
    let band = parse_deadband(source).unwrap().unwrap();
    assert_eq!(band.minimum_change(), 5);
    assert_eq!(band.minimum_interval_ms(), 1_000);
    for malformed in [
        "-- @deadband 0 1000",
        "-- @deadband 5 0",
        "-- @deadband five 1000",
        "-- @deadband 5",
        "-- @deadband 5 1000 extra",
    ] {
        assert!(
            parse_deadband(malformed).is_err(),
            "malformed declarations fail closed: {malformed}"
        );
    }

    let pending = PendingInstall {
        path: PathBuf::from("controller.lua"),
        label: "controller".into(),
        body: PackBody::Scenario(source.into()),
        subject: Subject::new([3; 32]),
        rings: default_rings(),
        watch_url: None,
        deadband: Some(band),
        release: None,
        signature_problem: None,
        update_of: None,
    };
    let review = review_line(&pending);
    assert!(review.contains("change >= 5"), "{review}");
    assert!(review.contains("interval >= 1000 ms"), "{review}");
}

#[test]
fn nested_logs_round_trip_through_disk() {
    let dir = std::env::temp_dir().join(format!("turnstone-nested-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gate = Gate::new();
    let subject = Subject::new([7u8; 32]);
    let mut nested = GraphLog::with_id(LogId::new("aa".repeat(32)));
    gate.project_grant(&mut nested, &Grant::new(subject, world_cap(), Mode::Write))
        .unwrap();

    save_nested(&dir, &"aa".repeat(32), &nested);
    let restored = load_nested(&dir, &"aa".repeat(32)).expect("log restored");
    assert_eq!(restored.revision(), nested.revision());
    assert!(
        restored
            .graph()
            .key_of(&Gate::projection_id(&world_cap()))
            .is_some(),
        "the grant projection survived the round trip"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Install as a build before 2026-12-22 did: the subject is the body's BLAKE3.
fn install_with_blake3_subject(app: &mut App, path: &Path) -> (Uuid, Subject) {
    let mut pending = stage_install(path).unwrap();
    let body = std::fs::read(path).unwrap();
    pending.subject = Subject::new(*proofs::Hash::of(&body).as_bytes());
    let subject = pending.subject;
    (install(app, pending).unwrap(), subject)
}

#[test]
fn an_install_from_before_sha256_keeps_its_identity_and_grants() {
    use servitor::AuthorityProvider;

    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!("turnstone-blake3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let path = app.data_root.join("keeper.lua");
    std::fs::write(&path, "mere.open('mere://kept/note')").unwrap();
    let (member, subject) = install_with_blake3_subject(&mut app, &path);

    let root = app.identity.as_ref().unwrap().master_public_key().to_bytes();
    let reopen = |app: &App| {
        rebuild(
            app.graph_runtimes.facets(),
            app.graph_runtimes.graph(),
            &app.session_dir(),
            Some(root),
        )
    };
    let rebuilt = reopen(&app);
    let binding = &rebuilt.residents[&member].binding;
    assert_eq!(binding.subject, subject);
    assert_eq!(binding.lifecycle, Lifecycle::Active);
    assert!(binding.revision.matches(&std::fs::read(&path).unwrap()));
    for ring in default_rings() {
        if let Some(cap) = ring.cap() {
            assert!(rebuilt.authority.covers(subject, &cap, Mode::Write), "{}", ring.name());
        }
    }

    // Before resident-admission.json existed, the state was imported from the graph.
    std::fs::remove_file(crate::resident_admission::path(&app.session_dir())).unwrap();
    assert_eq!(
        reopen(&app).residents[&member].binding.lifecycle,
        Lifecycle::Active
    );

    app.denizens = reopen(&app);
    let pending = stage_install(&path).unwrap();
    assert_ne!(pending.subject, subject, "a new install would use SHA-256");
    assert_eq!(install(&mut app, pending).unwrap(), member);
    assert_eq!(app.denizens.residents.len(), 1, "the same pack is not installed twice");

    #[cfg(feature = "lua")]
    {
        app.take_events();
        app.update(Action::RunDenizen { member });
        assert!(
            app.graph_runtimes
                .graph()
                .get_node_by_url("mere://kept/note")
                .is_some(),
            "{:?}",
            app.take_events()
        );
    }
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn a_stored_certificate_for_another_resource_grants_nothing() {
    use servitor::AuthorityProvider;

    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!("turnstone-resource-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let path = app.data_root.join("keeper.lua");
    std::fs::write(&path, "mere.open('mere://kept/note')").unwrap();
    let pending = stage_install(&path).unwrap();
    let subject = pending.subject;
    let member = install(&mut app, pending).unwrap();
    let root = app.identity.clone().unwrap();
    let key = root.master_public_key().to_bytes();
    let cap = default_rings().into_iter().find_map(|ring| ring.cap()).unwrap();
    let reopen = |app: &App| {
        rebuild(
            app.graph_runtimes.facets(),
            app.graph_runtimes.graph(),
            &app.session_dir(),
            Some(key),
        )
    };
    assert!(reopen(&app).authority.covers(subject, &cap, Mode::Write));

    let elsewhere = root_certificates(
        key,
        subject,
        &cap,
        Mode::Write,
        b"projection:elsewhere",
        1_000,
        None,
        0,
        [1; 32],
    );
    let signed: Vec<_> = elsewhere
        .into_iter()
        .map(|certificate| root.issue_certificate(certificate).unwrap())
        .collect();
    save_certs_strict(&app.session_dir(), &subject.to_hex(), &signed).unwrap();
    let rebuilt = reopen(&app);
    assert!(!rebuilt.authority.covers(subject, &cap, Mode::Write));
    assert!(rebuilt.residents.contains_key(&member), "still listed, without its grants");
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn certificates_stored_before_the_split_still_grant() {
    use servitor::AuthorityProvider;

    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!("turnstone-presplit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let path = app.data_root.join("keeper.lua");
    std::fs::write(&path, "mere.open('mere://kept/note')").unwrap();
    let pending = stage_install(&path).unwrap();
    let subject = pending.subject;
    install(&mut app, pending).unwrap();
    let issued = load_certs(&app.session_dir(), &subject.to_hex());
    assert!(issued.iter().all(|signed| signed.certificate.scope.actions.len() == 1));

    let root = app.identity.clone().unwrap();
    let cap = default_rings().into_iter().find_map(|ring| ring.cap()).unwrap();
    let mut earlier = issued
        .iter()
        .find(|signed| signed.certificate.scope.path_prefix == servitor::cap_path(&cap))
        .unwrap()
        .certificate
        .clone();
    earlier.scope.actions = ["read", "write"].map(String::from).into();
    let signed = root.issue_certificate(earlier).unwrap();
    save_certs_strict(&app.session_dir(), &subject.to_hex(), &[signed]).unwrap();
    let rebuilt = rebuild(
        app.graph_runtimes.facets(),
        app.graph_runtimes.graph(),
        &app.session_dir(),
        Some(root.master_public_key().to_bytes()),
    );
    assert!(rebuilt.authority.covers(subject, &cap, Mode::Read));
    assert!(rebuilt.authority.covers(subject, &cap, Mode::Write));
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn a_new_install_is_named_by_the_published_checksum() {
    let dir = std::env::temp_dir().join(format!("turnstone-sha256-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("abc.lua");
    std::fs::write(&path, "abc").unwrap();
    assert_eq!(
        stage_install(&path).unwrap().subject.to_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
