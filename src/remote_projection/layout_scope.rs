use super::*;

pub(super) fn layout_scope() -> ScopePath {
    ScopePath::parse(LAYOUT_SCOPE).expect("a valid scope")
}
