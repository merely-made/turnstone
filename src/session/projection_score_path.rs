use super::*;

pub fn projection_score_path(session_dir: &Path) -> PathBuf {
    session_dir.join(PROJECTION_SCORE_FILE)
}
