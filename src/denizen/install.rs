use super::*;

pub fn install(app: &mut App, pending: PendingInstall) -> Result<Uuid, String> {
    let Some(root) = app.identity.clone() else {
        return Err(PENDING_IDENTITY.to_string());
    };
    if let Some(error) = &app.denizens.admission_error {
        return Err(format!(
            "resident admission state needs owner repair before install: {error}"
        ));
    }
    let persisted_admission = crate::resident_admission::path(&app.session_dir());
    match persisted_admission.try_exists() {
        Ok(true) => {
            crate::resident_admission::load(&app.session_dir())?;
        },
        Ok(false) => {},
        Err(err) => {
            return Err(format!(
                "cannot inspect resident admission state before install: {err}"
            ));
        },
    }
    let body = match &pending.body {
        PackBody::Scenario(source) => source.as_bytes(),
        PackBody::Component(bytes) => bytes,
    };
    let updated = match &pending.update_of {
        Some(update) => {
            let resident = app
                .denizens
                .residents
                .get(&update.member)
                .ok_or_else(|| "the participant to update is no longer installed".to_string())?;
            let (subject, label) = (resident.subject, resident.label.clone());
            let world = subject.to_hex();
            save_nested(&app.session_dir(), &world, &resident.nested);
            let nested = load_nested(&app.session_dir(), &world)
                .filter(|kept| kept.revision() == resident.nested.revision())
                .ok_or_else(|| format!("cannot keep the world of {label}"))?;
            Some((subject, label, nested, updates::keep_previous(app, update.member)?))
        },
        None => None,
    };
    let earlier = Subject::new(*proofs::Hash::of(body).as_bytes());
    let subject = if let Some((subject, ..)) = &updated {
        *subject
    } else if app
        .denizens
        .residents
        .values()
        .any(|resident| resident.subject == earlier)
    {
        earlier
    } else {
        pending.subject
    };
    let revision = if updated.is_some() {
        BodyRevision::of(body)
    } else {
        crate::resident_admission::revision_of(subject, body)
            .ok_or_else(|| "the pack does not match its subject".to_string())?
    };
    let asks = asks(&pending);
    let label = updated.as_ref().map_or(&pending.label, |(_, label, ..)| label).clone();
    let deadband = pending.deadband;
    let hex = subject.to_hex();

    let key = app.graph_runtimes.visit(&denizen_url(subject));
    let member = app
        .graph_runtimes
        .graph()
        .get_node(key)
        .map(|n| n.id)
        .expect("the just-visited node exists");
    let _ = app
        .graph_runtimes
        .set_node_title_for(member, label.clone());
    let _ = app
        .graph_runtimes
        .set_node_nested_for(member, Some(LogId::new(hex.clone())));

    app.graph_runtimes
        .edit_facets(|facets| {
            crate::denizen::denizen_facets::write_denizen_binding(
                facets,
                member,
                &crate::denizen::denizen_facets::DenizenBinding::new(hex.clone(), pending.body.kind()),
            );
        })
        .map_err(|error| format!("cannot store participant binding: {error}"))?;
    if updated.is_some() {
        app.graph_runtimes
            .edit_facets(|facets| {
                for facet in [SCENARIO_SOURCE_FACET, COMPONENT_FACET] {
                    facets.remove(&member, &periplus::FacetId::new(facet));
                }
            })
            .map_err(|error| format!("cannot replace the participant body: {error}"))?;
    }
    match &pending.body {
        PackBody::Scenario(source) => {
            app.graph_runtimes
                .edit_facets(|facets| {
                    facets.set(
                        member,
                        periplus::FacetId::new(SCENARIO_SOURCE_FACET),
                        serde_json::json!(source),
                        &periplus::AcceptAll,
                    )
                })
                .map_err(|error| format!("cannot store participant source: {error}"))?
                .map_err(|error| format!("participant source facet refused: {error}"))?;
        },
        PackBody::Component(bytes) => {
            let file = format!("{}.wasm", if updated.is_some() { revision.0.to_hex() } else { hex.clone() });
            let target = component_path(&app.session_dir(), &file);
            let written = (|| -> std::io::Result<()> {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&target, bytes)
            })();
            match written {
                Ok(()) => {
                    app.graph_runtimes
                        .edit_facets(|facets| {
                            facets.set(
                                member,
                                periplus::FacetId::new(COMPONENT_FACET),
                                serde_json::json!(file),
                                &periplus::AcceptAll,
                            )
                        })
                        .map_err(|error| format!("cannot store component reference: {error}"))?
                        .map_err(|error| format!("component reference facet refused: {error}"))?;
                },
                Err(err) => {
                    return Err(format!("cannot store the component: {err}"));
                },
            }
        },
    }
    app.graph_runtimes
        .edit_facets(|facets| {
            facets.set(
                member,
                periplus::FacetId::new("scenario.label"),
                serde_json::json!(label),
                &periplus::AcceptAll,
            )
        })
        .map_err(|error| format!("cannot store participant label: {error}"))?
        .map_err(|error| format!("participant label facet refused: {error}"))?;

    let schedule: Option<servitor::Period> = pending
        .watch_url
        .as_ref()
        .and_then(|value| value.strip_prefix("every/"))
        .and_then(servitor::Period::parse);

    let app_watch: Option<servitor::ScopePath> = pending
        .watch_url
        .as_ref()
        .filter(|_| schedule.is_none())
        .filter(|value| {
            *value == crate::behaviors::APP_SCOPE_ROOT
                || value.starts_with(&format!("{}/", crate::behaviors::APP_SCOPE_ROOT))
        })
        .and_then(|value| servitor::ScopePath::parse(value).ok());

    let watched: Option<(Cap, servitor::ScopePath)> = pending
        .watch_url
        .as_ref()
        .filter(|_| app_watch.is_none() && schedule.is_none())
        .map(|url| {
            let key = app.graph_runtimes.visit(url);
            let id = app
                .graph_runtimes
                .graph()
                .get_node(key)
                .map(|node| node.id.to_string())
                .unwrap_or_else(|| url.clone());
            let scope =
                servitor::ScopePath::parse(&id).unwrap_or_else(|_| servitor::ScopePath::root());
            (Cap::Scope(scope.clone()), scope)
        });

    let (mut nested, previous_version) = match updated {
        Some((_, _, nested, previous)) => (nested, Some(previous)),
        None => (GraphLog::with_id(LogId::new(hex.clone())), None),
    };
    let updating = previous_version.is_some();
    let app_cap = app_watch.clone().map(Cap::Scope);
    let caps = install_caps(
        &pending.rings,
        watched.as_ref().map(|(cap, _)| cap).or(app_cap.as_ref()),
    );
    for (cap, mode) in &caps {
        let grant = Grant::new(subject, cap.clone(), *mode);
        if let Err(err) = app.denizens.gate.project_grant(&mut nested, &grant) {
            tracing::warn!(?err, "failed to project an install grant");
        }
    }
    save_nested(&app.session_dir(), &hex, &nested);

    let previous = app.denizens.admissions.get(member).cloned();
    let generation = if let Some(previous) = &previous {
        let previous_generation = previous.binding.generation;
        previous_generation
            .checked_add(1)
            .ok_or_else(|| "participant lifecycle generation exhausted".to_string())?
    } else {
        0
    };
    let issued_at = now_ms();
    let certs = issue_install_certificates_for_generation(
        root.as_ref(),
        subject,
        &caps,
        issued_at,
        generation,
    );
    let resource = residency_resource(&hex);
    let mut probe = DelegationTable::new(root.master_public_key().to_bytes());
    probe.set_now(issued_at);
    for cert in certs.iter().cloned() {
        probe
            .adopt(cert, &resource)
            .map_err(|err| format!("new participant certificate refused: {err:?}"))?;
    }
    if caps
        .iter()
        .any(|(cap, mode)| !servitor::AuthorityProvider::covers(&probe, subject, cap, *mode))
    {
        return Err("new participant certificates did not verify under the current profile".into());
    }
    let mut admissions = app.denizens.admissions.clone();
    let mut record =
        crate::resident_admission::ResidentAdmissions::active(member, subject, revision);
    record.binding.generation = generation;
    record.release = pending.release;
    record.asks = asks;
    record.previous = previous_version;
    if updating && let Some(previous) = &previous {
        // An update does not start a participant the person paused.
        record.binding.lifecycle = previous.binding.lifecycle;
        record.skipped = previous.skipped;
    }
    let mut denied = record.clone();
    denied.binding.lifecycle = Lifecycle::Revoked;
    admissions.insert(member, denied.clone());
    crate::resident_admission::save(&app.session_dir(), &admissions)?;
    app.denizens.admissions = admissions.clone();
    if let Some(resident) = app.denizens.residents.get_mut(&member) {
        resident.binding = denied.binding;
    }
    admissions.insert(member, record.clone());
    save_certs_strict(&app.session_dir(), &hex, &certs)?;
    crate::resident_admission::save(&app.session_dir(), &admissions)?;
    app.denizens.admissions = admissions;
    if updating {
        // The new certificates replace the old ones, so a dropped permission is gone.
        app.denizens.authority.revoke_root_grants(subject);
        app.watches.remove_subject(subject);
        app.app_watches.remove_subject(subject);
        app.time_watches.remove_subject(subject);
        app.deadbands.remove_subject(subject);
    }
    app.denizens.authority.set_now(issued_at);
    for cert in certs {
        app.denizens
            .authority
            .adopt(cert, &resource)
            .map_err(|err| format!("new participant certificate refused: {err:?}"))?;
    }
    app.denizens.residents.insert(
        member,
        Resident {
            subject,
            label,
            nested,
            binding: record.binding,
        },
    );

    if let Some((_, scope)) = watched {
        let authority = &app.denizens.authority;
        match app
            .watches
            .register(authority, subject, scope.clone(), subject.to_hex())
        {
            Ok(watch) => tracing::info!(scope = %watch.scope, "participant watch registered"),
            Err(err) => tracing::warn!(%err, %scope, "participant watch refused"),
        }
    }
    if let Some(period) = schedule {
        let started = app.now_ms.unwrap_or_default();
        app.time_watches.register(subject, period, started);
        tracing::info!(%period, "participant schedule registered");
    }
    if let Some(scope) = app_watch {
        let authority = &app.denizens.authority;
        match app
            .app_watches
            .register(authority, subject, scope.clone(), subject.to_hex())
        {
            Ok(watch) => tracing::info!(scope = %watch.scope, "participant app watch registered"),
            Err(err) => tracing::warn!(%err, %scope, "participant app watch refused"),
        }
    }
    if let Some(deadband) = deadband {
        app.deadbands.register(subject, deadband);
        tracing::info!(
            minimum_change = deadband.minimum_change(),
            minimum_interval_ms = deadband.minimum_interval_ms(),
            "participant deadband registered"
        );
    }
    save_watches(
        &app.session_dir(),
        &app.watches,
        &app.app_watches,
        &app.time_watches,
        &app.deadbands,
    );
    Ok(member)
}
