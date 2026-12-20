use super::*;

pub fn session_dir(data_root: &Path, id: SessionId) -> PathBuf {
    sessions_root(data_root).join(id.as_uuid().to_string())
}
