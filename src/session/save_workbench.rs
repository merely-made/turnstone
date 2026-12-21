use super::*;

pub fn save_workbench(
    data_root: &Path,
    workbench: &platen::Workbench,
    limits: platen::FormeLimits,
) -> Result<(), String> {
    workbench.validate_limits(limits)?;
    let json = workbench
        .to_persisted_json()
        .map_err(|error| error.to_string())?;
    let path = data_root.join(WORKBENCH_FILE);
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, json)
        .and_then(|()| std::fs::rename(&temporary, &path))
        .map_err(|error| {
            format!(
                "Reading layout could not be saved to {}: {error}",
                path.display()
            )
        })
}
