use super::*;

pub(super) fn admit_inner(
    directory: &Path,
    invite: &PlaceInviteV1,
    identity: &dyn IdentityProvider,
    settings: &PlaceWorkerSettings,
) -> Result<AdmittedPlace, String> {
    invite
        .validate()
        .map_err(|error| format!("place invitation: {error}"))?;
    let binding = &invite.binding;
    let local_root = identity.persona_public_key().to_bytes();

    let now_ms = settings.authority_clock.now_ms();
    if now_ms > invite.not_after_ms {
        return Err(format!(
            "invitation expired at {}",
            crate::place::utc_ms(invite.not_after_ms)
        ));
    }

    if binding.root.0 == binding.moot.0 || binding.chat.0 == binding.moot.0 {
        return Err("invitation reuses the Moot id as a Commons scope".to_string());
    }
    if binding.root.0 == binding.chat.0 {
        return Err("invitation gives the graph and chat the same scope".to_string());
    }

    let stores = place_store_dir(directory);
    std::fs::create_dir_all(&stores).map_err(|error| format!("create place store: {error}"))?;
    let moot = pollster::block_on(MootFile::open(
        stores.join("gemot"),
        MootId(binding.moot.0),
        invite.founder,
        settings.retention.clone(),
    ))
    .map_err(|error| format!("open Gemot store: {error}"))?;
    let evidence = invite
        .governance
        .verified_bytes("governance artifact")
        .map_err(|error| format!("place invitation: {error}"))?;
    let receipt = pollster::block_on(
        moot.import_plain_drop(std::io::Cursor::new(evidence), invite_drop_limits()),
    )
    .map_err(|error| format!("import Gemot evidence: {error}"))?;
    if receipt.snapshot.moot_id != MootId(binding.moot.0) {
        return Err("Gemot evidence addresses another Moot".to_string());
    }

    let members = &receipt.snapshot.membership.members;
    if !members.iter().any(|member| member.member == local_root) {
        return Err("Gemot membership does not contain this Personae root".to_string());
    }
    if !members.iter().any(|member| member.member == invite.inviter) {
        return Err("invitation names an author outside Gemot membership".to_string());
    }

    let control = GroupControlFrame::from_bytes(
        invite
            .key_welcome
            .verified_bytes("key welcome artifact")
            .map_err(|error| format!("place invitation: {error}"))?,
    )
    .map_err(|error| format!("decode group welcome: {error}"))?;
    let direct = GroupDirectFrame::from_bytes(
        invite
            .key_direct
            .verified_bytes("recipient welcome artifact")
            .map_err(|error| format!("place invitation: {error}"))?,
    )
    .map_err(|error| format!("decode recipient welcome: {error}"))?;
    let group_id = GroupSessionId(binding.moot.0);
    if control.group != group_id || direct.group != group_id {
        return Err("group welcome addresses another group".to_string());
    }
    if direct.control != control.id {
        return Err("recipient welcome belongs to another control frame".to_string());
    }
    let mut group = load_group_session(directory, identity, binding.moot.0)
        .map_err(|error| format!("{error}; prepare a group identity before joining"))?;
    if direct.recipient != group.member() {
        return Err("group welcome is addressed to another recipient".to_string());
    }

    let inviter_prekey = gemot::moot::directory::offered_prekey(
        invite
            .inviter_prekey
            .verified_bytes("inviter pre-key artifact")
            .map_err(|error| format!("place invitation: {error}"))?,
    )
    .map_err(|error| format!("decode inviter pre-key: {error}"))?;
    if inviter_prekey.group != group_id {
        return Err("inviter pre-key belongs to another group".to_string());
    }
    let writers = pollster::block_on(moot.machine_directory().snapshot()).map_err(|e| e.to_string())?;
    let attested = writers.seat(&inviter_prekey)
        .map_err(|error| format!("verify inviter pre-key: {error}"))?;
    if attested != invite.inviter {
        return Err("inviter pre-key attests a different Personae root".to_string());
    }
    writers
        .register_seat(&mut group, &inviter_prekey)
        .map_err(|error| format!("register inviter pre-key: {error}"))?;
    group
        .process(invite.inviter, &control, Some(&direct))
        .map_err(|error| format!("process group welcome: {error}"))?;
    match group.current_epoch() {
        None => return Err("group welcome produced no current epoch".to_string()),
        Some(epoch) if epoch != invite.expected_epoch => {
            return Err(
                "group welcome installed an epoch the invitation does not name".to_string(),
            );
        },
        Some(_) => {},
    }
    if receipt.snapshot.membership.auth_heads != invite.membership_heads {
        return Err("invitation pins membership heads that Gemot did not converge to".to_string());
    }

    let (projection, contacts) = if invite.private_welcome.is_some() || invite.inviter == local_root {
        welcome_machine::receive(
            directory, identity, &moot, &writers, &inviter_prekey, invite, now_ms,
        )?
    } else if let Some(artifact) = &invite.projection_grant {
        let bytes = artifact
            .verified_bytes("projection grant artifact")
            .map_err(|error| format!("place invitation: {error}"))?;
        let grant = crate::place::projection_host::decode_grant(bytes)?;
        if grant.check().is_err() {
            return Err("projection grant does not verify".to_string());
        }
        if grant.certificate.subject != local_root {
            return Err("projection grant names another subject".to_string());
        }
        let cert = &grant.certificate;
        let place = binding.moot.0;
        if writers.author(invite.inviter, cert.issuer).is_err()
            || cert.parent != DelegationParent::Root(root_grant_id(place))
            || cert.scope != crate::place::projection_host::projection_scope(place)
            || cert.remaining_delegation_depth != 1
            || now_ms < cert.not_before_ms
            || cert.expires_at_ms.is_some_and(|end| now_ms >= end)
        {
            return Err("projection grant does not authorize this visit".into());
        }
        (Some(bytes.to_vec()), invite.rendezvous.clone())
    } else {
        (None, invite.rendezvous.clone())
    };
    save_group_session(directory, identity, &group)?;
    if let Some(bytes) = projection {
        crate::place::rendezvous::save_projection_grant(directory, &bytes)?;
    }
    crate::session::save_place_binding(directory, binding)
        .map_err(|error| format!("persist place binding: {error}"))?;
    Ok(AdmittedPlace {
        contacts,
        binding: binding.clone(),
        moot: MootCache {
            membership_epoch: receipt.snapshot.membership.epoch,
            members: members.len(),
            roster_members: receipt.snapshot.roster.members.len(),
            delegated_certificates: receipt.snapshot.delegated_certificates,
            standing_operations: receipt.snapshot.standing_operations,
        },
        group_members: group
            .members()
            .map_err(|error| format!("materialize group membership: {error}"))?
            .len(),
    })
}
