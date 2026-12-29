use super::*;

#[allow(clippy::too_many_arguments)]
pub(crate) fn author_invitation_with(
    moot: &MootFile,
    group: &mut PlaceGroup,
    directory: &Path,
    binding: &PlaceBindingV1,
    identity: &dyn IdentityProvider,
    joiner_prekey: &[u8],
    not_after_ms: u64,
    rendezvous: Vec<crate::place::invite::RendezvousV1>,
    projection_grant: Option<SignedDelegationCertificate>,
) -> Result<(PlaceInviteV1, stickleback::Operation<GroupKeyExt>), String> {
    binding
        .validate()
        .map_err(|error| format!("place binding: {error}"))?;
    let directory_keys = moot.machine_directory();
    let (prekey, joiner_root) = pollster::block_on(directory_keys.take_offer(joiner_prekey))
        .map_err(|error| format!("verify joiner pre-key: {error}"))?;
    let inviter_key = sealed_prekey_bytes(directory, identity, binding.moot.0)?;
    let inviter = gemot::moot::directory::offered_prekey(&inviter_key).map_err(|e| e.to_string())?;
    let writers = pollster::block_on(directory_keys.snapshot()).map_err(|e| e.to_string())?;
    if writers.seat(&inviter).map_err(|e| e.to_string())? != identity.persona_public_key().to_bytes() {
        return Err("inviter pre-key names another persona".into());
    }

    let snapshot = pollster::block_on(moot.snapshot())
        .map_err(|error| format!("materialize Gemot: {error}"))?;
    if !snapshot
        .membership
        .members
        .iter()
        .any(|member| member.member == joiner_root)
    {
        return Err("Gemot membership does not contain the invited root".to_string());
    }

    let mut evidence = Vec::new();
    pollster::block_on(moot.export_plain_drop(
        &mut evidence,
        DropExportProfile::default(),
        DropLimits::default(),
    ))
    .map_err(|error| format!("export Gemot evidence: {error}"))?;

    let mut next = group.copy()?;
    writers.register_seat(&mut next, &prekey)
        .map_err(|error| format!("register joiner pre-key: {error}"))?;
    let dispatch = next
        .add(prekey.recipient)
        .map_err(|error| format!("welcome the joiner: {error}"))?;
    let direct = dispatch
        .direct_for(prekey.recipient)
        .ok_or_else(|| "welcome carries no frame for the invited recipient".to_string())?;
    let expected_epoch = next
        .current_epoch()
        .ok_or_else(|| "welcoming a member installed no epoch".to_string())?;
    let added = group
        .commit(directory, identity, next, std::slice::from_ref(&dispatch))?
        .pop()
        .expect("one dispatch authors one frame");

    let invite = PlaceInviteV1 {
        version: crate::place::invite::PLACE_INVITE_VERSION,
        binding: binding.clone(),
        founder: snapshot.governance.founder,
        inviter: identity.persona_public_key().to_bytes(),
        inviter_prekey: inline_artifact(&inviter_key),
        governance: inline_artifact(&evidence),
        key_welcome: inline_artifact(
            &dispatch
                .control
                .to_bytes()
                .map_err(|error| format!("encode welcome control: {error}"))?,
        ),
        key_direct: inline_artifact(
            &direct
                .to_bytes()
                .map_err(|error| format!("encode welcome frame: {error}"))?,
        ),
        expected_epoch,
        membership_heads: snapshot.membership.auth_heads,
        not_after_ms,
        rendezvous,
        private_welcome: None,
        projection_grant: projection_grant
            .as_ref()
            .map(crate::place::projection_host::encode_grant)
            .transpose()?
            .as_deref()
            .map(inline_artifact),
    };
    Ok((invite, added))
}
