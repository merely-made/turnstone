use super::*;

pub fn archived_world_path(session_dir: &Path, log_id: &str) -> PathBuf {
    session_dir
        .join("denizens")
        .join("archive")
        .join(format!("{log_id}.json"))
}
