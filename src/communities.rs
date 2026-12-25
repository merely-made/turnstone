use crate::place::utc_ms;
use crate::place::{OfflinePlaceSnapshot, PlaceBindingV1, PlaceId, PlaceMemberAccess};
use community_list::records::{Access, Chosen, Moot, Place, Standing};
use community_list::{Found, persona_of};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) use community_list::{Event, Keeper, Listed, Note, Report};

pub(crate) fn opened(
    binding: &PlaceBindingV1,
    snapshot: &OfflinePlaceSnapshot,
    joined: bool,
    at_ms: u64,
) -> Note {
    use crate::place::PlaceStanding as Now;
    let own = |member: &&crate::place::PlaceMember| member.root == snapshot.personae_root;
    let access = snapshot.members.iter().find(own).map(|own| own.access);
    let standing = match (snapshot.standing, access) {
        (Now::MembershipRevoked, _) | (Now::Member, None) => Standing::MembershipRevoked,
        (Now::GrantRevoked, _) => Standing::GrantRevoked,
        (Now::GrantExpired { at_ms }, _) => Standing::GrantExpired { at_ms },
        (Now::Member, Some(access)) => Standing::Member {
            access: Some(match access {
                PlaceMemberAccess::Pull => Access::Pull,
                PlaceMemberAccess::Read => Access::Read,
                PlaceMemberAccess::Write => Access::Write,
                PlaceMemberAccess::Manage => Access::Manage,
            }),
        },
    };
    Note {
        event: if joined { Event::Joined } else { Event::Open },
        persona: persona_of(&snapshot.personae_root),
        moot: Moot(binding.moot.0),
        at_ms,
        found: Some(Found {
            founder: Some(snapshot.founder),
            name: Some(snapshot.name.clone()),
            standing,
            place: Some(Place {
                root: binding.root.0,
                chat: binding.chat.0,
                default_channel: binding.default_channel.clone(),
            }),
        }),
    }
}

pub(crate) fn told(event: Event, root: &[u8; 32], moot: PlaceId, at_ms: u64) -> Note {
    Note {
        event,
        persona: persona_of(root),
        moot: Moot(moot.0),
        at_ms,
        found: None,
    }
}

pub(crate) fn open_here(sessions: &Path) -> BTreeSet<Moot> {
    let folders = std::fs::read_dir(sessions).into_iter().flatten().flatten();
    folders
        .map(|folder| folder.path())
        .filter(|folder| matches!(crate::session::load_place_left(folder), Ok(None)))
        .filter_map(|folder| crate::session::load_place_binding(&folder).ok()?)
        .map(|binding| Moot(binding.moot.0))
        .collect()
}

pub(crate) fn line(one: &Listed) -> String {
    let (community, seen) = (&one.belonging.community, &one.belonging.seen);
    let name = one.name();
    if community.chosen == Chosen::Left {
        return format!("{name}: you left it at {}", utc_ms(community.at_ms));
    }
    let standing = match seen.as_ref().map(|seen| seen.standing) {
        None | Some(Standing::Member { access: None }) => "member".into(),
        Some(Standing::Member {
            access: Some(access),
        }) => match access {
            Access::Pull | Access::Read => "member, can read".into(),
            Access::Write => "member, can write".into(),
            Access::Manage => "member, can manage".into(),
        },
        Some(Standing::MembershipRevoked) => "your membership was revoked".to_owned(),
        Some(Standing::GrantRevoked) => "your grant was revoked".into(),
        Some(Standing::GrantExpired { at_ms }) => {
            format!("your grant expired at {}", utc_ms(at_ms))
        },
    };
    let here = if one.here {
        ""
    } else {
        "; not open on this device, which needs an invitation of its own"
    };
    format!("{name}: {standing}{here}")
}

#[cfg(test)]
mod tests;
