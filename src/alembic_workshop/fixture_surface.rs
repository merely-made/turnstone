use super::*;

pub(crate) fn fixture_surface(id: Uuid) -> bool {
    EXAMPLES.iter().any(|example| example.id == id)
}
