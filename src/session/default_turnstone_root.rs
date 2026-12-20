use super::*;

pub fn default_turnstone_root() -> PathBuf {
    if let Some(root) = std::env::var_os("TURNSTONE_ROOT") {
        return PathBuf::from(root);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("turnstone")
}
