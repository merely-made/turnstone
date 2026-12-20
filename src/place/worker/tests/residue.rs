use super::*;

pub(super) fn residue(directory: &Path) -> (bool, bool, bool) {
    (
        place_store_dir(directory).exists(),
        place_secrets_dir(directory).exists(),
        crate::session::place_binding_path(directory).exists(),
    )
}
