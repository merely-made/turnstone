use super::*;

pub(super) fn found_and_invite(
    tag: &str,
    seed: u8,
    joiner: &InMemoryProvider,
    access: crate::place::PlaceInviteAccess,
) -> ServedFounder {
    found_and_invite_with(tag, seed, joiner, access, settings(), None)
}
