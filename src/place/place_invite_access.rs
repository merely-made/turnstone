#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaceInviteAccess {
    #[default]
    Writer,
    Reader,
}
