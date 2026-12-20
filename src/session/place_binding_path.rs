use super::*;

pub fn place_binding_path(session_dir: &Path) -> PathBuf {
    session_dir.join(PLACE_FILE)
}
