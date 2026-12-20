#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceBindingError {
    UnsupportedVersion(u16),
    EmptyDefaultChannel,
    DefaultChannelTooLong(usize),
    DefaultChannelHasControl,
}
