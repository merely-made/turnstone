//! D47. Adding another seat of an existing member is not an invitation
//! to another person. Only the group welcome is fresh.
use super::*;
use crate::place::invite::{P2PANDA_ENDPOINT_TICKET, RendezvousV1};
use eidetic::pack::{from_canonical, to_canonical};
use gemot::moot::directory::{PlaceWriters, open_delivery, private_delivery};

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Forwarded {
    place: [u8; 32],
    grant: Option<Vec<u8>>,
    contacts: Vec<String>,
    not_after_ms: u64,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn check_original(
    moot: &MootFile,
    writers: &PlaceWriters,
    person: [u8; 32],
    bytes: &[u8],
    now: u64,
) -> Result<Option<u64>, String> {
    let id = moot.moot_id().0;
    let grant = crate::place::projection_host::decode_grant(bytes)?;
    let cert = &grant.certificate;
    if grant.check().is_err()
        || cert.parent != DelegationParent::Root(root_grant_id(id))
        || cert.subject != person
        || cert.scope != crate::place::projection_host::projection_scope(id)
        || cert.remaining_delegation_depth != 1
        || now < cert.not_before_ms
        || cert.expires_at_ms.is_some_and(|end| now >= end)
    {
        return Err("the original document permission is not valid".into());
    }
    // A forwarding member is not the holder. Tie the original signing
    // machine to the same live place grant and its original dates.
    let snapshot = pollster::block_on(moot.snapshot()).map_err(err)?;
    let grants = pollster::block_on(moot.delegations()).map_err(err)?;
    let active = grants.projections(id, &snapshot.governance.rules, now);
    if !active.iter().any(|given| {
        given.active
            && given.subject == person
            && given.not_before_ms == cert.not_before_ms
            && given.expires_at_ms == cert.expires_at_ms
            && writers.author(given.issuer, cert.issuer).is_ok()
            && snapshot
                .membership
                .members
                .iter()
                .any(|m| m.member == given.issuer)
    }) {
        return Err("the original holder no longer authorizes this visit".into());
    }
    Ok(cert.expires_at_ms)
}

pub(crate) fn welcome_machine(
    open: &mut OpenPlace,
    identity: &dyn IdentityProvider,
    prekey: &[u8],
    now: u64,
    rendezvous: Vec<RendezvousV1>,
) -> Result<PlaceInviteV1, String> {
    let place = open.binding.moot.0;
    let directory = open.moot.machine_directory();
    let (_, member) = pollster::block_on(directory.take_offer(prekey)).map_err(err)?;
    if member != open.subject || member != identity.persona_public_key().to_bytes() {
        return Err("a private welcome must be for your own machine".into());
    }
    let writers = pollster::block_on(directory.snapshot()).map_err(err)?;
    let snapshot = pollster::block_on(open.moot.snapshot()).map_err(err)?;
    let grants = pollster::block_on(open.moot.delegations()).map_err(err)?;
    if !snapshot
        .membership
        .members
        .iter()
        .any(|m| m.member == member)
        || local_standing(
            &snapshot.membership.members,
            &grants,
            &snapshot.governance.rules,
            place,
            member,
            now,
        )
        .refusal()
        .is_some()
    {
        return Err("this member can no longer welcome a machine".into());
    }
    let mut end = now.saturating_add(INVITE_LIFETIME_MS);
    let grant = crate::place::rendezvous::read_projection_grant(&open.directory)?;
    let contacts = if let Some(bytes) = &grant {
        if let Some(expiry) = check_original(&open.moot, &writers, member, bytes, now)? {
            end = end.min(expiry);
        }
        let (tickets, valid_until) =
            crate::place::rendezvous::checked_contacts(&open.directory, &open.binding, now)?;
        end = end.min(valid_until);
        tickets
    } else {
        Vec::new()
    };
    let clear = to_canonical(&Forwarded {
        place,
        grant,
        contacts,
        not_after_ms: end,
    })
    .map_err(err)?;
    let private = private_delivery(&writers, &open.writer, prekey, &clear).map_err(err)?;
    let (mut invite, added) = author_invitation_with(
        &open.moot,
        &mut open.group,
        &open.directory,
        &open.binding,
        identity,
        prekey,
        end,
        rendezvous,
        None,
    )?;
    invite.private_welcome = Some(inline_artifact(&private));
    invite.validate().map_err(err)?;
    if let Some(lanes) = &open.lanes {
        lanes.publish_group_key(added)?;
    }
    open.readmit_parked()?;
    Ok(invite)
}

pub(super) fn receive(
    directory: &Path,
    identity: &dyn IdentityProvider,
    moot: &MootFile,
    writers: &PlaceWriters,
    inviter: &GroupPrekeyBundle,
    invite: &PlaceInviteV1,
    now: u64,
) -> Result<(Option<Vec<u8>>, Vec<RendezvousV1>), String> {
    let place = moot.moot_id().0;
    let private = invite
        .private_welcome
        .as_ref()
        .ok_or("missing private welcome")?;
    if invite.projection_grant.is_some()
        || invite.inviter != identity.persona_public_key().to_bytes()
    {
        return Err("a private welcome cannot issue a permission or change member".into());
    }
    let sealed = private.verified_bytes("private welcome").map_err(err)?;
    let storage = sealed_group_store(directory, identity, place)?;
    let inbox: Vec<u8> = storage
        .load_record(MACHINE_INBOX_RECORD)
        .map_err(err)?
        .ok_or("prepare a private welcome inbox on this machine")?;
    let offer = sealed_prekey_bytes(directory, identity, place)?;
    let inbox = GroupSession::from_bytes(&inbox).map_err(err)?;
    let clear = open_delivery(writers, inviter, &offer, inbox, sealed).map_err(err)?;
    let transfer: Forwarded = from_canonical(&clear).map_err(err)?;
    if transfer.place != place || transfer.not_after_ms != invite.not_after_ms {
        return Err("the forwarded place or end date changed".into());
    }
    if let Some(bytes) = &transfer.grant {
        check_original(moot, writers, invite.inviter, bytes, now)?;
    }
    let mut contacts: Vec<_> = transfer
        .contacts
        .into_iter()
        .map(|hint| RendezvousV1 {
            carrier: P2PANDA_ENDPOINT_TICKET.into(),
            hint,
        })
        .collect();
    for hint in invite.dialable() {
        if !contacts.contains(hint) && contacts.len() < crate::place::invite::MAX_RENDEZVOUS {
            contacts.push(hint.clone());
        }
    }
    let mut checked = invite.clone();
    checked.rendezvous = contacts;
    checked.validate().map_err(err)?;
    Ok((transfer.grant, checked.rendezvous))
}
