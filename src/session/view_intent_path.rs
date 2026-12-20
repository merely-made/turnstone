use super::*;

pub fn view_intent_path(session_dir: &Path) -> PathBuf {
    session_dir.join(VIEW_INTENT_FILE)
}
