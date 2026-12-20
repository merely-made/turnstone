use super::*;

#[test]
fn a_rerooted_profile_refuses_automatic_certificate_reissue() {
    use servitor::AuthorityProvider;

    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!("turnstone-reroot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let pack = app.data_root.join("keeper.lua");
    std::fs::write(&pack, "mere.open('mere://kept/note')").unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    let subject = app.denizens.residents.values().next().unwrap().subject;
    let navigate = crate::ring::Ring::Navigate.cap().unwrap();
    let session_ring = crate::ring::Ring::Session.cap().unwrap();

    let new_root = identity::InMemoryProvider::from_seed([77u8; 32]);
    let rebuilt = crate::denizen::rebuild(
        app.graph_runtimes.facets(),
        app.graph_runtimes.graph(),
        &app.session_dir(),
        Some(identity::IdentityProvider::master_public_key(&new_root).to_bytes()),
    );
    assert_eq!(
        rebuilt.residents.len(),
        1,
        "the resident remains inspectable after the migration"
    );
    assert!(
        !rebuilt
            .authority
            .covers(subject, &navigate, servitor::Mode::Write),
        "a mismatched chain cannot be silently replaced from projections"
    );
    assert!(
        !rebuilt
            .authority
            .covers(subject, &session_ring, servitor::Mode::Write),
        "and the heal preserves the review exactly: nothing widens"
    );
    let stored = crate::denizen::load_certs(&app.session_dir(), &subject.to_hex());
    assert!(!stored.is_empty());
    assert!(
        stored.iter().all(|signed| signed.certificate.issuer
            != identity::IdentityProvider::master_public_key(&new_root).to_bytes()),
        "the old chain is retained intact rather than reissued"
    );
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn corrupt_admission_state_refuses_install_without_replacing_tombstones() {
    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!(
        "turnstone-corrupt-admission-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir().join("denizens")).unwrap();
    std::fs::write(
        crate::resident_admission::path(&app.session_dir()),
        "{ malformed",
    )
    .unwrap();
    let pack = app.data_root.join("keeper.lua");
    std::fs::write(&pack, "mere.open('mere://kept/note')").unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    assert!(app.denizens.residents.is_empty());
    assert!(crate::resident_admission::load(&app.session_dir()).is_err());
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn swapped_script_body_is_refused_before_runtime_execution() {
    let mut app = App::test_stub();
    app.data_root =
        std::env::temp_dir().join(format!("turnstone-swapped-body-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let pack = app.data_root.join("keeper.lua");
    std::fs::write(&pack, "mere.open('mere://kept/note')").unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    let member = *app.denizens.residents.keys().next().unwrap();
    app.graph_runtimes
        .edit_facets(|facets| {
            facets.set(
                member,
                periplus::FacetId::new(crate::denizen::SCENARIO_SOURCE_FACET),
                serde_json::json!("mere.open('mere://swapped')"),
                &periplus::AcceptAll,
            )
        })
        .unwrap()
        .unwrap();
    app.update(Action::RunDenizen { member });
    assert!(app.take_events().iter().any(
        |event| matches!(event, AppEvent::DenizenRefused(reason) if reason.contains("body changed"))
    ));
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn install_delegates_from_the_profile_identity_and_uninstall_revokes_it() {
    use servitor::AuthorityProvider;

    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!("turnstone-revoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let root = app.personae_root().unwrap();
    assert_eq!(
        app.denizens.authority.root(),
        root,
        "rooted on the profile identity"
    );

    let pack = app.data_root.join("keeper.lua");
    std::fs::write(&pack, "mere.open('mere://kept/note')").unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    let (member, subject) = {
        let (&m, r) = app.denizens.residents.iter().next().unwrap();
        (m, r.subject)
    };
    let navigate = crate::ring::Ring::Navigate.cap().unwrap();
    let session_ring = crate::ring::Ring::Session.cap().unwrap();
    assert!(
        app.denizens
            .authority
            .covers(subject, &navigate, servitor::Mode::Write),
        "the reviewed ring is authorized by a verified certificate chain"
    );
    assert!(
        !app.denizens
            .authority
            .covers(subject, &session_ring, servitor::Mode::Write),
        "an unreviewed ring was never delegated"
    );
    let certs = crate::denizen::certs_path(&app.session_dir(), &subject.to_hex());
    assert!(certs.is_file(), "the signed delegations persisted");

    app.update(Action::UninstallDenizen { member });
    assert!(app.denizens.residents.is_empty(), "no longer resident");
    assert!(
        !app.denizens
            .authority
            .covers(subject, &navigate, servitor::Mode::Write),
        "the delegation is revoked, so the ring is no longer authorized"
    );
    assert!(
        crate::denizen::denizen_facets::read_denizen_binding(app.graph_runtimes.facets(), member).is_none(),
        "un-resided: the agency facet is gone"
    );
    assert!(
        !certs.is_file(),
        "and its certificates cannot resurrect it on adopt"
    );
    assert!(
        app.take_events()
            .iter()
            .any(|e| matches!(e, AppEvent::DenizenUninstalled(_))),
        "the uninstall is observable"
    );
    assert!(
        app.graph_runtimes.graph().get_node_by_id(member).is_some(),
        "revoking authority does not delete the node"
    );
    assert!(
        crate::denizen::nested_log_path(&app.session_dir(), &subject.to_hex()).is_file(),
        "nor its world"
    );
    assert!(
        !app.denizen_actions()
            .iter()
            .any(|(label, _)| label.starts_with("Run ")),
        "the Run row is gone with the residency"
    );
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn deleting_a_denizen_archives_its_world_and_recovery_restores_residency() {
    let mut app = App::test_stub();
    app.data_root =
        std::env::temp_dir().join(format!("turnstone-bin-world-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let pack = app.data_root.join("keeper.lua");
    std::fs::write(&pack, "mere.open('mere://kept/note')").unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    let (member, world_id, world_revision) = {
        let (&member, resident) = app.denizens.residents.iter().next().unwrap();
        (
            member,
            resident.subject.to_hex(),
            resident.nested.revision(),
        )
    };
    assert!(
        crate::denizen::nested_log_path(&app.session_dir(), &world_id).is_file(),
        "the world is live before the delete"
    );

    let fx = app.update(Action::DeleteFocusedNode);
    let record = fx
        .iter()
        .find_map(|e| match e {
            Effect::RecordDeleted { record } => Some(record.clone()),
            _ => None,
        })
        .expect("delete stages a bin record: {fx:?}");
    assert_eq!(record.node_id, member);
    assert_eq!(record.nested.as_deref(), Some(world_id.as_str()));
    assert!(
        record
            .facets
            .as_ref()
            .and_then(|f| f.get(crate::denizen::denizen_facets::DENIZEN_BINDING))
            .is_some(),
        "the tombstone carries the facet bundle incl. the binding"
    );
    assert!(
        !crate::denizen::nested_log_path(&app.session_dir(), &world_id).is_file(),
        "the live slot is empty"
    );
    assert!(
        crate::denizen::archived_world_path(&app.session_dir(), &world_id).is_file(),
        "the world moved to the archive slot, never orphaned"
    );
    assert!(
        app.denizens.residents.is_empty(),
        "the runtime entry left with the node"
    );
    assert!(
        crate::denizen::denizen_facets::read_denizen_binding(app.graph_runtimes.facets(), member).is_none(),
        "the live facets went to the tombstone"
    );

    app.apply_update(Update::BinListed {
        records: vec![record],
    });
    app.update(Action::RecoverDeletedNode(member));
    assert!(
        crate::denizen::nested_log_path(&app.session_dir(), &world_id).is_file(),
        "the world is live again"
    );
    assert!(
        !crate::denizen::archived_world_path(&app.session_dir(), &world_id).is_file(),
        "the archive slot emptied"
    );
    assert!(
        crate::denizen::denizen_facets::read_denizen_binding(app.graph_runtimes.facets(), member).is_some(),
        "the binding facet restored"
    );
    let resident = app
        .denizens
        .residents
        .get(&member)
        .expect("the recovered denizen resides again");
    assert_eq!(
        resident.nested.revision(),
        world_revision,
        "the same world, not a fresh one"
    );
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn empty_recycle_bin_forgets_on_command() {
    let mut app = App::test_stub();
    let fx = app.update(Action::EmptyRecycleBin);
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::EmptyRecycleBin)),
        "nothing to empty lowers no effect: {fx:?}"
    );

    app.apply_update(Update::BinListed {
        records: vec![
            crate::action::RemovedRecord {
                node_id: uuid::Uuid::new_v4(),
                url: "https://a.test".into(),
                title: None,
                tags: Vec::new(),
                deleted_at_ms: 2,
                nested: None,
                facets: None,
            },
            crate::action::RemovedRecord {
                node_id: uuid::Uuid::new_v4(),
                url: "https://b.test".into(),
                title: None,
                tags: Vec::new(),
                deleted_at_ms: 1,
                nested: None,
                facets: None,
            },
        ],
    });
    let fx = app.update(Action::EmptyRecycleBin);
    assert!(
        fx.iter().any(|e| matches!(e, Effect::EmptyRecycleBin)),
        "a non-empty bin lowers the clear effect: {fx:?}"
    );
    app.apply_update(Update::BinListed {
        records: Vec::new(),
    });
    assert!(
        app.removed.is_empty(),
        "the mirror is empty after the bin clears"
    );
}

#[test]
fn composing_a_gloss_pane_toggles_sections_on_its_own_leaf() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(crate::panes::PaneKindId::new(
        crate::panes::kind::GLOSS,
    )));
    let pane = app.active_pane.expect("the summoned gloss is active");

    let sections = |app: &App| match app.pane_content(pane) {
        Some(PaneContent::Gloss(cfg)) => cfg.sections.clone(),
        _ => panic!("the active pane is a Gloss"),
    };
    assert_eq!(sections(&app), vec!["downloads"]);

    let offered = app.session_actions();
    assert!(
        offered
            .iter()
            .any(|(label, _)| label == "Overview: add section — Removed"),
        "pane-scoped add row is offered: {offered:?}"
    );

    let fx = app.update(Action::TogglePaneSection {
        pane,
        section: "removed".to_string(),
    });
    assert_eq!(
        sections(&app),
        vec!["downloads".to_string(), "removed".to_string()]
    );
    assert!(
        fx.iter().any(|e| matches!(e, Effect::SaveSession)),
        "the composition persists with the layout: {fx:?}"
    );
    assert!(
        app.session_actions()
            .iter()
            .any(|(label, _)| label == "Overview: remove section — Removed")
    );

    app.update(Action::TogglePaneSection {
        pane,
        section: "removed".to_string(),
    });
    assert_eq!(sections(&app), vec!["downloads"]);
    let fx = app.update(Action::TogglePaneSection {
        pane,
        section: "downloads".into(),
    });
    assert!(sections(&app).is_empty(), "Downloads can be removed too");
    assert!(
        fx.iter()
            .any(|effect| matches!(effect, Effect::SaveSession))
    );
}

#[test]
fn available_actions_lead_with_the_contextual_rows() {
    let mut app = App::test_stub();
    app.update(Action::SummonPane(crate::panes::PaneKindId::new(
        crate::panes::kind::GLOSS,
    )));
    let rows = app.available_actions();

    let first_static = rows
        .iter()
        .position(|(label, _)| label == "Fit to view")
        .expect("the static registry is in the catalog");
    let a_contextual = rows
        .iter()
        .position(|(label, _)| label.starts_with("Overview: add section"))
        .expect("the active pane's rows are in the catalog");
    assert!(
        a_contextual < first_static,
        "contextual rows lead the static registry: {rows:?}"
    );

    assert_eq!(
        rows.len(),
        app.session_actions().len()
            + app.place_founding_actions().len()
            + crate::action::palette_actions().len()
    );

    let snap = crate::observe::snapshot(&app);
    let labels: Vec<String> = rows.into_iter().map(|(label, _)| label).collect();
    assert_eq!(snap.available_actions, labels);
}
