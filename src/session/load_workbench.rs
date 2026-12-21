use super::*;

pub fn load_workbench(
    data_root: &Path,
    present: &std::collections::HashSet<uuid::Uuid>,
    limits: platen::FormeLimits,
) -> Result<platen::Workbench, String> {
    let path = data_root.join(WORKBENCH_FILE);
    let json = match std::fs::read_to_string(&path) {
        Ok(json) => json,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(platen::Workbench::new());
        },
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    platen::Workbench::from_persisted_json_with_limits(&json, present, limits)
        .map_err(|reason| format!("Reading layout preserved at {}: {reason}", path.display()))
}
