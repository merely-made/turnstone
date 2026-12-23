use std::path::Path;

pub use command_packs::{HeldPack, Level, PACKS_DIR, PackHost, PackListing, PackRow, RunRecord, UpdatePolicy};

pub const APP_TARGET: &str = "app";
pub const PACK_CATEGORY: &str = "pack";
const SCHEMA: &str = "turnstone.pack/v1";

pub fn open(data_root: &Path) -> PackHost {
    PackHost::open(data_root, SCHEMA)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::{Path, PathBuf};

    pub(crate) fn copy_fixture(to: &Path) -> PathBuf {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/command-packs/demo-pack");
        let root = to.join("demo-pack");
        std::fs::create_dir_all(&root).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            std::fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
        }
        root
    }
}
