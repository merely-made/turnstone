use super::*;

pub fn load_or_empty(dir: &Path) -> Result<ResidentRuns, String> {
    load_or_empty_with_limits(dir, StorageLimits::default())
}
