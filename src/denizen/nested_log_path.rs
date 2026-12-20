use super::*;

pub fn nested_log_path(session_dir: &Path, log_id: &str) -> PathBuf {
    session_dir.join("denizens").join(format!("{log_id}.json"))
}
