use super::*;

pub fn archive_world(session_dir: &Path, log_id: &str) -> std::io::Result<()> {
    let live = nested_log_path(session_dir, log_id);
    if !live.is_file() {
        return Ok(());
    }
    let archived = archived_world_path(session_dir, log_id);
    if let Some(parent) = archived.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&live, &archived)
}
