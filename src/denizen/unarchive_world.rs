use super::*;

pub fn unarchive_world(session_dir: &Path, log_id: &str) -> std::io::Result<()> {
    let archived = archived_world_path(session_dir, log_id);
    if !archived.is_file() {
        return Ok(());
    }
    let live = nested_log_path(session_dir, log_id);
    if let Some(parent) = live.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&archived, &live)
}
