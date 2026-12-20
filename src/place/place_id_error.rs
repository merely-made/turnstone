#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceIdError {
    pub(super) kind: &'static str,
    pub(super) reason: &'static str,
}
