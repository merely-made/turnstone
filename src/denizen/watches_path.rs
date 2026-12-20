use super::*;

pub fn watches_path(session_dir: &Path) -> PathBuf {
    session_dir.join("denizens").join("watches.txt")
}
