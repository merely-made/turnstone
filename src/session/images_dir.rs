use super::*;

pub(super) fn images_dir(data_root: &Path) -> std::path::PathBuf {
    data_root.join("images")
}
