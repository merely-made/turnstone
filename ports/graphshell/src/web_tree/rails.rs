use super::*;

#[cfg(feature = "product")]
pub(super) fn activity_rail(page: &TreePage) -> Option<Child> {
    instrument::activity_rail(page)
}
#[cfg(not(feature = "product"))]
pub(super) fn activity_rail(_: &TreePage) -> Option<Child> {
    None
}
#[cfg(feature = "product")]
pub(super) fn document_rail(page: &TreePage) -> Option<Child> {
    instrument::document_rail(page)
}
#[cfg(not(feature = "product"))]
pub(super) fn document_rail(_: &TreePage) -> Option<Child> {
    None
}
