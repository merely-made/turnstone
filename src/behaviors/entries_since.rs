use super::*;

pub fn entries_since(app: &App, cursor: u64) -> Vec<CommittedEntry> {
    let Some(origin) = app.behavior_origin() else {
        return Vec::new();
    };
    projected_tail(app, origin, cursor)
        .map(|(_, entries)| entries)
        .unwrap_or_default()
}
