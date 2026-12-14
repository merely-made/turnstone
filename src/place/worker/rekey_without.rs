// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Remove `member`'s recipient from the group and rotate, so what is authored
/// next is sealed to an epoch it never receives.
///
/// The recipient comes from the group session's own pre-key bindings, not
/// from a record beside them: this profile resolves whoever it registered,
/// which is every root it welcomed. A root it cannot resolve is REFUSED
/// rather than skipped, because revoking in Gemot without rotating would
/// leave the member reading. One already removed has been rotated away from,
/// so it authors nothing.
pub(super) fn rekey_without(
    open: &mut OpenPlace,
    identity: &dyn IdentityProvider,
    member: [u8; 32],
) -> Result<Vec<stickleback::Operation<GroupKeyExt>>, String> {
    let Some(recipient) = open.group.session.recipient_for_root(member) else {
        return Err(NO_GROUP_RECIPIENT.to_string());
    };
    let present = open
        .group
        .session
        .members()
        .map_err(|error| format!("read group membership: {error}"))?
        .contains(&recipient);
    if !present {
        return Ok(Vec::new());
    }
    let mut next = open.group.copy()?;
    let dispatches = rotate_without(&mut next, [recipient])?;
    let authored = open
        .group
        .commit(&open.directory, identity, next, &dispatches)?;
    // A key-handle refresh: what the rotation makes readable is re-admitted
    // before the caller's snapshot folds.
    open.readmit_parked()?;
    Ok(authored)
}

/// Compute removal and rotation on the caller's isolated, uncommitted session.
/// The selected group's owner persists it and decides when old epochs can go.
pub(super) fn rotate_without(
    session: &mut GroupSession,
    recipients: impl IntoIterator<Item = stickleback::GroupRecipientId>,
) -> Result<Vec<GroupSessionDispatch>, String> {
    let mut dispatches = Vec::new();
    for recipient in recipients {
        dispatches.push(
            session
                .remove(recipient)
                .map_err(|error| format!("remove the member from the group: {error}"))?,
        );
    }
    dispatches.push(
        session
            .update()
            .map_err(|error| format!("rotate the group: {error}"))?,
    );
    Ok(dispatches)
}
