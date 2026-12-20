use super::*;

pub fn place_store_dir(session_dir: &Path) -> PathBuf {
    session_dir.join("place")
}
