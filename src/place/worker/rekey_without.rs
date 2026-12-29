use super::*;

pub(super) fn rekey_without(
    open: &mut OpenPlace,
    identity: &dyn IdentityProvider,
    member: [u8; 32],
) -> Result<Vec<stickleback::Operation<GroupKeyExt>>, String> {
    let mut recipients = open.group.session.recipients_for_root(member);
    if recipients.is_empty() {
        return Err(NO_GROUP_RECIPIENT.to_string());
    }
    let present = open
        .group
        .session
        .members()
        .map_err(|error| format!("read group membership: {error}"))?;
    recipients.retain(|seat| present.contains(seat));
    if recipients.is_empty() {
        return Ok(Vec::new());
    }
    let mut next = open.group.copy()?;
    let dispatches = rotate_without(&mut next, recipients)?;
    let authored = open
        .group
        .commit(&open.directory, identity, next, &dispatches)?;
    open.readmit_parked()?;
    Ok(authored)
}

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
