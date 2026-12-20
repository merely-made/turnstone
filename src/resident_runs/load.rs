use super::*;

pub fn load(dir: &Path) -> Result<ResidentRuns, String> {
    load_with_limits(dir, StorageLimits::default())
}
