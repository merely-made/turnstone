use super::*;

pub fn purge_archived_world(session_dir: &Path, log_id: &str) {
    let archived = archived_world_path(session_dir, log_id);
    if archived.is_file()
        && let Err(err) = std::fs::remove_file(&archived)
    {
        tracing::warn!(%err, log_id, "failed to purge an archived participant world");
    }
}
