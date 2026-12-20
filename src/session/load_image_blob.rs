use super::*;

pub fn load_image_blob(data_root: &Path, hex: &str) -> Option<Vec<u8>> {
    std::fs::read(images_dir(data_root).join(hex)).ok()
}
