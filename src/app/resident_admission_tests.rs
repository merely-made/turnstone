use super::*;

use crate::action::Action;
use crate::observe::AppEvent;
use servitor::resident::Lifecycle;

fn installed_app(name: &str, source: &str) -> (App, uuid::Uuid) {
    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!(
        "turnstone-resident-admission-app-{}-{}",
        name,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let pack = app.data_root.join(format!("{name}.lua"));
    std::fs::write(&pack, source).unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    let member = *app.denizens.residents.keys().next().unwrap();
    (app, member)
}

#[test]
fn pause_skips_manual_runs_and_resume_is_durable() {
    let (mut app, member) = installed_app("pause", "mere.open('mere://pause')");
    app.set_denizen_paused(member, true).unwrap();

    app.update(Action::RunDenizen { member });
    assert!(app.take_events().iter().any(|event| {
        matches!(event, AppEvent::DenizenRefused(reason) if reason.contains("paused; trigger skipped"))
    }));
    let paused = crate::resident_admission::load(&app.session_dir()).unwrap();
    let record = paused.get(member).unwrap();
    assert_eq!(record.binding.lifecycle, Lifecycle::Paused);
    assert_eq!(record.skipped, 1);

    let reopened = crate::denizen::rebuild(
        app.graph_runtimes.facets(),
        app.graph_runtimes.graph(),
        &app.session_dir(),
        app.personae_root(),
    );
    app.denizens = reopened;
    app.update(Action::RunDenizen { member });
    assert!(app.take_events().iter().any(|event| {
        matches!(event, AppEvent::DenizenRefused(reason) if reason.contains("paused; trigger skipped"))
    }));
    let reopened = crate::resident_admission::load(&app.session_dir()).unwrap();
    assert_eq!(
        reopened.get(member).unwrap().binding.lifecycle,
        Lifecycle::Paused
    );
    assert_eq!(reopened.get(member).unwrap().skipped, 2);
    app.set_denizen_paused(member, false).unwrap();
    let resumed = crate::resident_admission::load(&app.session_dir()).unwrap();
    assert_eq!(
        resumed.get(member).unwrap().binding.lifecycle,
        Lifecycle::Active
    );
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[cfg(feature = "lua")]
#[test]
fn a_node_a_script_made_leads_back_to_its_checksum_after_a_restart() {
    let source = "mere.open('mere://made')";
    let (mut app, member) = installed_app("changes", source);
    app.update(Action::RunDenizen { member });
    let events = app.take_events();
    let made = app
        .graph_runtimes
        .graph()
        .get_node_by_url("mere://made")
        .unwrap_or_else(|| panic!("{events:?}"))
        .1
        .id
        .to_string();
    let runs = crate::resident_changes::open(&app.session_dir()).that_changed(&made);
    assert_eq!(runs.len(), 1);
    let revision = app.denizens.residents[&member].binding.revision;
    assert!(revision.matches(source.as_bytes()));
    assert_eq!(runs[0].digest, crate::resident_admission::revision_text(&revision));
}

#[test]
fn uninstall_persists_revocation_and_rebuild_rejects_lagging_binding() {
    let (mut app, member) = installed_app("revoke", "mere.open('mere://revoke')");
    let binding = crate::denizen::denizen_facets::read_denizen_binding(app.graph_runtimes.facets(), member).unwrap();
    app.update(Action::UninstallDenizen { member });

    let revoked = crate::resident_admission::load(&app.session_dir()).unwrap();
    assert_eq!(
        revoked.get(member).unwrap().binding.lifecycle,
        Lifecycle::Revoked
    );
    app.graph_runtimes
        .edit_facets(|facets| crate::denizen::denizen_facets::write_denizen_binding(facets, member, &binding))
        .unwrap();
    let rebuilt = crate::denizen::rebuild(
        app.graph_runtimes.facets(),
        app.graph_runtimes.graph(),
        &app.session_dir(),
        app.personae_root(),
    );
    assert_eq!(
        rebuilt.residents.get(&member).unwrap().binding.lifecycle,
        Lifecycle::Revoked
    );
    assert_eq!(
        rebuilt.admissions.get(member).unwrap().binding.lifecycle,
        Lifecycle::Revoked
    );
    app.denizens = rebuilt;
    assert!(
        app.graph_runtimes
            .graph()
            .get_node_by_url("mere://revoke")
            .is_none()
    );
    app.update(Action::RunDenizen { member });
    assert!(app.take_events().iter().any(|event| {
        matches!(event, AppEvent::DenizenRefused(reason) if reason.contains("Revoked"))
    }));
    assert!(
        app.graph_runtimes
            .graph()
            .get_node_by_url("mere://revoke")
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[test]
fn duplicate_subjects_refuse_manual_routing_without_actions() {
    let (mut app, first) = installed_app("duplicate-first", "mere.open('mere://first')");
    let second_source = app.data_root.join("duplicate-second.lua");
    std::fs::write(&second_source, "mere.open('mere://second')").unwrap();
    app.update(Action::InstallDenizen {
        path: second_source.display().to_string(),
    });
    app.update(Action::ConfirmInstallDenizen);
    let second = *app
        .denizens
        .residents
        .keys()
        .find(|member| **member != first)
        .unwrap();
    let subject = app.denizens.residents[&first].subject;
    app.denizens.residents.get_mut(&second).unwrap().subject = subject;
    app.denizens
        .residents
        .get_mut(&second)
        .unwrap()
        .binding
        .subject = subject;
    app.denizens
        .admissions
        .get_mut(second)
        .unwrap()
        .binding
        .subject = subject;

    assert!(
        app.graph_runtimes
            .graph()
            .get_node_by_url("mere://first")
            .is_none()
    );
    app.update(Action::RunDenizen { member: first });
    assert!(app.take_events().iter().any(|event| {
        matches!(event, AppEvent::DenizenRefused(reason) if reason.contains("subject routing is ambiguous"))
    }));
    assert!(
        app.graph_runtimes
            .graph()
            .get_node_by_url("mere://first")
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[cfg(feature = "lua")]
#[test]
fn revoking_only_the_watch_scope_refuses_the_wake_but_keeps_base_authority() {
    use servitor::AuthorityProvider;

    let mut app = App::test_stub();
    app.data_root = std::env::temp_dir().join(format!(
        "turnstone-resident-admission-scoped-revoke-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&app.data_root);
    std::fs::create_dir_all(app.session_dir()).unwrap();
    let pack = app.data_root.join("scoped-revoke.lua");
    std::fs::write(
        &pack,
        "-- @watch https://example.com/notes/\nmere.write('mere://summary', mere.trigger())",
    )
    .unwrap();
    app.update(Action::InstallDenizen {
        path: pack.display().to_string(),
    });
    if let Some(pending) = app.pending_install.as_mut() {
        pending.rings.push(crate::ring::Ring::Author);
    }
    app.update(Action::ConfirmInstallDenizen);
    let member = *app.denizens.residents.keys().next().unwrap();
    let subject = app.denizens.residents[&member].subject;
    let participant_author = mere::model::author::Author::script(
        subject.to_hex(),
        crate::resident_admission::revision_text(&app.denizens.residents[&member].binding.revision),
    )
    .via("turnstone");
    app.update(Action::ReseedLayout);
    let _ = app.take_events();
    let watch_scope = app
        .watches
        .watches()
        .iter()
        .find(|watch| watch.subject == subject)
        .expect("the install registered the declared watch")
        .scope
        .clone();
    let watch_cap = servitor::Cap::Scope(watch_scope);
    let watch_path = servitor::delegation::cap_path(&watch_cap);
    let watch_cert = crate::denizen::load_certs(&app.session_dir(), &subject.to_hex())
        .into_iter()
        .find(|signed| signed.certificate.scope.path_prefix == watch_path)
        .expect("the install persisted the declared watch certificate");
    assert!(app.denizens.authority.covers(
        subject,
        &crate::denizen::read_cap(),
        servitor::Mode::Write
    ));
    assert!(app.denizens.authority.covers(
        subject,
        &crate::denizen::world_cap(),
        servitor::Mode::Write
    ));
    assert!(
        app.denizens
            .authority
            .covers(subject, &watch_cap, servitor::Mode::Read)
    );

    let before_positive = app.journal.lock().unwrap().entries().len();
    app.update(Action::OpenAddress(
        "https://example.com/notes/one".to_string(),
    ));
    let positive_writes = app
        .journal
        .lock()
        .unwrap()
        .entries()
        .iter()
        .skip(before_positive)
        .filter(|entry| entry.author == participant_author)
        .count();
    assert!(
        positive_writes > 0,
        "an authorized watched wake produced participant-attributed work"
    );

    app.denizens.authority.revoke(watch_cert.certificate.id());
    assert!(app.denizens.authority.covers(
        subject,
        &crate::denizen::read_cap(),
        servitor::Mode::Write
    ));
    assert!(app.denizens.authority.covers(
        subject,
        &crate::denizen::world_cap(),
        servitor::Mode::Write
    ));
    assert!(
        !app.denizens
            .authority
            .covers(subject, &watch_cap, servitor::Mode::Read)
    );

    let _ = app.take_events();
    let before_revoked = app.journal.lock().unwrap().entries().len();
    app.update(Action::OpenAddress(
        "https://example.com/notes/two".to_string(),
    ));
    let revoked_writes = app
        .journal
        .lock()
        .unwrap()
        .entries()
        .iter()
        .skip(before_revoked)
        .filter(|entry| entry.author == participant_author)
        .count();
    assert_eq!(
        revoked_writes, 0,
        "the revoked wake produced no participant work"
    );
    assert!(app.take_events().iter().any(|event| {
        matches!(event, AppEvent::DenizenRefused(reason)
            if reason.contains("read authority") || reason.contains("admission refused"))
    }));
    let _ = std::fs::remove_dir_all(&app.data_root);
}

#[cfg(feature = "lua")]
#[test]
fn undoing_a_script_after_a_restart_takes_back_what_it_did_and_keeps_later_changes() {
    use crate::let_in::LetIn;
    let (mut app, member) =
        installed_app("undo", "mere.open('mere://made') mere.open('mere://mine')");
    app.update(Action::RunDenizen { member });
    let page = |app: &App, url: &str| {
        app.graph_runtimes.graph().get_node_by_url(url).map(|(key, node)| (key, node.id))
    };
    assert!(page(&app, "mere://made").is_some(), "{:?}", app.take_events());
    let (mine, _) = page(&app, "mere://mine").unwrap();
    app.graph_runtimes.active_canvas_mut().ingest_graph(|graph| {
        graph.insert_node_tags(mine, vec!["keep".into()]);
        true
    });

    let session = app.session_dir();
    app.resident_changes = Some(crate::resident_changes::open(&session));
    let row = crate::let_in::listing(&app).residents.remove(0);
    assert_eq!((row.changes.runs, row.changes.undoable), (1, 1), "{row:?}");
    assert!(row.checksum.starts_with("sha256:"));

    app.update(Action::UninstallDenizen { member });
    let (who, _, _) = crate::let_in::listing(&app).removed.remove(0);
    assert!(matches!(who, LetIn::Removed(_)));
    app.update(Action::UndoLetInChanges { who });
    assert!(page(&app, "mere://made").is_none());
    assert!(page(&app, "mere://mine").is_some());
    assert!(app.take_events().iter().any(|event| {
        matches!(event, AppEvent::LetInUndone { kept } if *kept > 0)
    }));
    assert!(crate::let_in::listing(&app).removed.is_empty(), "it is undone once");
    let _ = std::fs::remove_dir_all(&app.data_root);
}
