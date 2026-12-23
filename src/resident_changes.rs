use std::path::Path;

use command_packs::{DEFAULT_RUNS_KEPT, RunLog, RunRecord, now_unix};

pub fn open(session: &Path) -> RunLog {
    RunLog::open(session.join("denizens").join("changes.jsonl"), DEFAULT_RUNS_KEPT)
}

/// A script or component's run: who ran, its checksum, and the nodes it changed.
pub fn run(label: String, subject: String, revision: String, changed: Vec<String>) -> RunRecord {
    RunRecord {
        at_unix: now_unix(),
        name: label,
        digest: revision,
        level: None,
        command: subject,
        target: None,
        changed,
        receipt: None,
    }
}
