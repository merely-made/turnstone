use super::*;

pub fn save_watches(
    session_dir: &Path,
    graph: &servitor::WatchTable,
    app: &servitor::WatchTable,
    time: &servitor::TimeWatchTable,
    deadbands: &servitor::DeadbandTable,
) {
    let mut lines: Vec<String> = Vec::new();
    lines.extend(
        graph
            .to_wire_lines()
            .into_iter()
            .map(|l| format!("graph {l}")),
    );
    lines.extend(app.to_wire_lines().into_iter().map(|l| format!("app {l}")));
    lines.extend(
        time.to_wire_lines()
            .into_iter()
            .map(|l| format!("time {l}")),
    );
    lines.extend(
        deadbands
            .to_wire_lines()
            .into_iter()
            .map(|l| format!("deadband {l}")),
    );
    let target = watches_path(session_dir);
    let result = (|| -> std::io::Result<()> {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            &target,
            lines.join(
                "
",
            ),
        )
    })();
    if let Err(err) = result {
        tracing::warn!(%err, path = ?target, "failed to persist participant watches");
    }
}
