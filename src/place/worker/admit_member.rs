use super::*;

pub(super) fn admit_member(
    moot: &MootFile,
    binding: &PlaceBindingV1,
    identity: &dyn IdentityProvider,
    joiner_root: [u8; 32],
    access: crate::place::PlaceInviteAccess,
    now_ms: u64,
    expires_at_ms: Option<u64>,
    projection_offered: bool,
) -> Result<AdmittedOps, String> {
    use crate::place::PlaceInviteAccess;
    let moot_id = binding.moot.0;
    let snapshot = pollster::block_on(moot.snapshot())
        .map_err(|error| format!("materialize Gemot: {error}"))?;
    let projection = if projection_offered && matches!(access, PlaceInviteAccess::Writer) {
        Some(crate::place::projection_host::issue_projection_grant(
            identity,
            moot_id,
            joiner_root,
            now_ms,
            expires_at_ms,
        )?)
    } else {
        None
    };
    let mut authored = AdmittedOps {
        projection,
        ..AdmittedOps::default()
    };
    if !snapshot
        .membership
        .members
        .iter()
        .any(|member| member.member == joiner_root)
    {
        authored.membership = Some(
            pollster::block_on(moot.membership_store().author_for_identity(
                identity,
                MootMembershipAction::Add {
                    member: joiner_root,
                    access: match access {
                        PlaceInviteAccess::Writer => MootAccessLevel::Write,
                        PlaceInviteAccess::Reader => MootAccessLevel::Read,
                    },
                },
            ))
            .map_err(|error| format!("add the invited root to membership: {error}"))?,
        );
    }
    if matches!(access, PlaceInviteAccess::Writer) {
        authored.delegation = Some(
            pollster::block_on(moot.delegation_store().author_issue(
                &founder_signing_key(identity, moot_id)?,
                &snapshot.governance.rules,
                place_delegation(
                    identity,
                    moot_id,
                    joiner_root,
                    now_ms,
                    now_ms,
                    expires_at_ms,
                )?,
            ))
            .map_err(|error| format!("delegate the Commons domains: {error}"))?,
        );
    }
    Ok(authored)
}
