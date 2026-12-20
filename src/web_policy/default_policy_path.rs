use super::*;

pub fn default_policy_path(data_root: &Path) -> PathBuf {
    data_root
        .join("profiles")
        .join("default")
        .join("web-policy.json")
}
