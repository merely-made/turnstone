use super::*;

pub fn rebuild(
    app_facets: &pandect::NodeFacetStore,
    graph: &kernel::graph::Graph,
    session_dir: &Path,
    root: Option<[u8; 32]>,
) -> Denizens {
    let mut denizens = root.map_or_else(Denizens::pending, Denizens::new);
    denizens.authority.set_now(now_ms());
    let admission_path = crate::resident_admission::path(session_dir);
    let missing_admission_state = match admission_path.try_exists() {
        Ok(missing) => !missing,
        Err(err) => {
            denizens.admission_error =
                Some(format!("cannot inspect resident admission state: {err}"));
            false
        },
    };
    let mut imported_admission_state = false;
    if !missing_admission_state {
        match crate::resident_admission::load(session_dir) {
            Ok(state) => denizens.admissions = state,
            Err(err) => {
                denizens.admission_error = Some(err.clone());
                tracing::warn!(%err, "participant admission state is corrupt; all residents fail closed");
            },
        }
    }
    for (member, binding) in crate::denizen::denizen_facets::read_denizen_bindings(app_facets) {
        let Ok(raw) = hex_to_bytes(&binding.subject) else {
            tracing::warn!(member = %member, "participant binding with unparseable subject; skipped");
            continue;
        };
        let subject = Subject::new(raw);
        let borne = graph
            .get_node_key_by_id(member)
            .and_then(|key| graph.get_node(key))
            .and_then(|node| node.nested.as_ref())
            .map(|log| log.as_str().to_string());
        let log_id = match borne {
            Some(id) => id,
            None => {
                tracing::warn!(member = %member, "participant binding on a node bearing no world; skipped");
                continue;
            },
        };
        let nested = load_nested(session_dir, &log_id)
            .unwrap_or_else(|| GraphLog::with_id(LogId::new(log_id.clone())));
        let resource = residency_resource(&subject.to_hex());
        let stored = load_certs(session_dir, &subject.to_hex());
        let verifies = root.is_some_and(|root| {
            let mut probe = servitor::delegation::DelegationTable::new(root);
            for cert in &stored {
                if let Err(err) = probe.adopt(cert.clone(), &resource) {
                    tracing::warn!(?err, member = %member, "stored participant certificate refused");
                }
            }
            probe.certificates().any(|cert| probe.verify_chain(cert).is_ok())
        });
        for cert in stored.into_iter().filter(|_| verifies) {
            // The probe above already reported any refusal.
            let _ = denizens.authority.adopt(cert, &resource);
        }
        let label = app_facets
            .get(&member, &periplus::FacetId::new("scenario.label"))
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| log_id[..8.min(log_id.len())].to_string());
        let body = resident_body(app_facets, member, session_dir);
        // An updated body no longer hashes to the subject; the record names it.
        let recorded = denizens
            .admissions
            .get(member)
            .filter(|record| record.binding.subject == subject)
            .map(|record| record.binding.revision);
        let matched = body.as_deref().and_then(|body| {
            recorded
                .filter(|revision| revision.matches(body))
                .or_else(|| crate::resident_admission::revision_of(subject, body))
        });
        let body_matches_subject = matched.is_some();
        let revision = matched.or_else(|| body.as_deref().map(BodyRevision::of));
        let binding = match (
            denizens.admissions.get(member),
            revision,
            verifies && body_matches_subject,
        ) {
            (Some(record), Some(revision), _)
                if record.binding.id == crate::resident_admission::resident_id(member)
                    && record.binding.subject == subject
                    && record.binding.revision == revision =>
            {
                record.binding.clone()
            },
            (None, Some(revision), true) if missing_admission_state => {
                imported_admission_state = true;
                let record = crate::resident_admission::ResidentAdmissions::active(
                    member, subject, revision,
                );
                let binding = record.binding.clone();
                denizens.admissions.insert(member, record);
                binding
            },
            (_, Some(revision), _) => {
                crate::resident_admission::ResidentAdmissions::revoked(member, subject, revision)
                    .binding
            },
            (_, None, _) => {
                crate::resident_admission::ResidentAdmissions::revoked(
                    member,
                    subject,
                    BodyRevision::of(&[]),
                )
                .binding
            },
        };
        if !body_matches_subject {
            tracing::warn!(member = %member, "participant body matches neither its record nor its subject; refused");
        }
        denizens.residents.insert(
            member,
            Resident {
                subject,
                label,
                nested,
                binding,
            },
        );
    }
    if imported_admission_state
        && let Err(err) = crate::resident_admission::save(session_dir, &denizens.admissions)
    {
        tracing::warn!(%err, "cannot persist imported participant admission state; refusing imported residents");
        for resident in denizens.residents.values_mut() {
            resident.binding.lifecycle = Lifecycle::Revoked;
        }
    }
    denizens
}
