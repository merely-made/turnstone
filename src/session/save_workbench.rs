use super::*;

pub fn save_workbench(data_root: &Path, workbench: &platen::Workbench) {
    match workbench.to_persisted_json() {
        Ok(json) => {
            let path = data_root.join(WORKBENCH_FILE);
            if let Err(err) = std::fs::write(&path, json) {
                tracing::warn!(%err, path = ?path, "failed to persist the workbench tiling");
            }
        },
        Err(err) => tracing::warn!(%err, "failed to serialize the workbench tiling"),
    }
}
