use super::*;

pub fn save_lens_spaces(data_root: &Path, lenses: &[Option<FrisketLayout>]) {
    if let Err(err) = frisket_store::save_lens_spaces(data_root, lenses) {
        tracing::warn!(%err, "failed to persist the lens windows");
    }
}
