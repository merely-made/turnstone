use super::*;

pub(super) fn visit_dial(
    open: &OpenPlace,
    directory: &Path,
    identity: &dyn crate::place::lanes::PlaceIdentity,
    holder_root: [u8; 32],
    settings: &PlaceWorkerSettings,
) -> Result<crate::place::lanes::HolderDial, String> {
    let at_ms = settings.authority_clock.now_ms();
    let snapshot = pollster::block_on(open.moot.snapshot())
        .map_err(|error| format!("materialize Gemot: {error}"))?;
    let delegations = pollster::block_on(open.moot.delegations())
        .map_err(|error| format!("materialize Gemot delegations: {error}"))?;
    if let Some(reason) = local_standing(
        &snapshot.membership.members,
        &delegations,
        &snapshot.governance.rules,
        open.binding.moot.0,
        open.subject,
        at_ms,
    )
    .refusal()
    {
        return Err(format!(
            "this profile cannot visit a held document: {reason}"
        ));
    }
    let lanes = open
        .lanes
        .as_ref()
        .ok_or_else(|| "this place is not live, so no holder can be reached".to_string())?;
    let grant = crate::place::rendezvous::load_projection_grant(directory).ok_or_else(|| {
        "this profile holds no projection grant for this place; a reader is not admitted \
         to a held document"
            .to_string()
    })?;
    let ticket = crate::place::rendezvous::load_rendezvous(
        directory,
        &open.binding,
        settings.authority_clock.now_ms(),
    )?
    .into_iter()
    .next()
    .ok_or_else(|| "no rendezvous for the mere holding this document".to_string())?;
    let nonce = place_tag(
        b"turnstone.place.visit-nonce.v1/",
        *blake3::hash(
            &[
                &holder_root[..],
                &open.binding.moot.0[..],
                &settings.authority_clock.now_ms().to_le_bytes()[..],
            ]
            .concat(),
        )
        .as_bytes(),
    );
    crate::place::lanes::holder_dial(lanes, &ticket, &grant, identity, nonce)
        .map(|dial| dial.for_holder(holder_root))
}
