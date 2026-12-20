use super::*;

pub fn sessions_root(data_root: &Path) -> PathBuf {
    data_root.join("sessions")
}
