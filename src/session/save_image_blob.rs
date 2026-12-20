use super::*;

pub fn save_image_blob(data_root: &Path, hex: &str, bytes: &[u8]) {
    if let Err(error) = try_save_image_blob(data_root, hex, bytes) {
        tracing::warn!(%error, "failed to persist an image blob");
    }
}
