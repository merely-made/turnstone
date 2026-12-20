use super::*;

pub(super) fn graph_scope() -> ScopePath {
    ScopePath::parse(GRAPH_SCOPE).expect("a valid scope")
}
