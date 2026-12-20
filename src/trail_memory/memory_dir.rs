use super::*;

pub fn memory_dir(session_dir: &Path) -> PathBuf {
    session_dir.join("memory")
}
