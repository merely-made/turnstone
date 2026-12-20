use super::*;

pub fn component_path(session_dir: &Path, file: &str) -> PathBuf {
    session_dir.join("denizens").join(file)
}
