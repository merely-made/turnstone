use super::*;

pub(crate) fn withdrawn_projection_grants(
    open: &OpenPlace,
    identity: &dyn crate::place::lanes::PlaceIdentity,
) -> Result<Vec<SignedDelegationRevocation>, String> {
    let moot_id = open.binding.moot.0;
    let local = identity.persona_public_key().to_bytes();
    let snapshot = pollster::block_on(open.moot.snapshot())
        .map_err(|error| format!("materialize Gemot: {error}"))?;
    let delegations = pollster::block_on(open.moot.delegations())
        .map_err(|error| format!("materialize Gemot delegations: {error}"))?;
    delegations
        .projections(moot_id, &snapshot.governance.rules, 0)
        .into_iter()
        .filter(|grant| grant.issuer == local && grant.directly_revoked)
        .map(|grant| {
            crate::place::projection_host::projection_grant_revocation(
                identity,
                moot_id,
                grant.subject,
                grant.not_before_ms,
                grant.expires_at_ms,
                grant.not_before_ms,
            )
        })
        .collect()
}
