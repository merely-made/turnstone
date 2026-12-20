#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceArtifactKind {
    Card,
    Contact {
        session: crate::panes::SessionId,
        generation: u64,
    },
    Prekey {
        access: crate::place::PlaceInviteAccess,
        lifetime_ms: Option<u64>,
    },
    Invite,
}
