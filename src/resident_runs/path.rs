use super::*;

pub fn path(dir: &Path) -> PathBuf {
    dir.join("denizens").join("resident-runs.json")
}
