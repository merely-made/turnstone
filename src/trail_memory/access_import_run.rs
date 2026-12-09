// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The one-way import of stored browsing traces into access history (synthesis
//! D37, F7). It runs when a session's memory opens. It never deletes,
//! truncates or rewrites a trace manifest: it reads each stored segment,
//! converts it with [`imported_records`] and saves the records whose ids are
//! absent. Ids are derived from the segment, so the run can be repeated or
//! resumed after an interruption without a duplicate. A completion marker
//! only saves the next open the walk; the ids are the guard.

use eidetic::BrowsingMemory;
use muniment::Backend as _;

use super::access_import::{ImportContext, imported_records};
use super::access_store::AccessLog;
use super::access_writer::{APPLICATION, PRIVACY, address_container};

/// The slot that says every stored trace has been imported.
pub(super) const IMPORT_MARKER: &str = "turnstone.access-import/v1";

/// What one import pass did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ImportReport {
    /// Records saved by this pass.
    pub added: usize,
    /// Records already present, left alone.
    pub present: usize,
    /// The pass reached the end and wrote the completion marker.
    pub complete: bool,
    /// The marker was already there, so nothing was read.
    pub skipped: bool,
}

/// Import every stored trace into `log`. `stop_after` ends the pass early,
/// before the marker, once that many records were added: the way a test
/// interrupts a run.
pub(super) fn run(
    store: &mut muniment::FjallStore,
    log: &mut AccessLog,
    device: &str,
    stop_after: Option<usize>,
) -> Result<ImportReport, String> {
    let mut report = ImportReport::default();
    let marker = pollster::block_on(store.get(IMPORT_MARKER)).map_err(|err| err.to_string())?;
    if marker.is_some() {
        report.skipped = true;
        report.complete = true;
        return Ok(report);
    }
    let memory = pollster::block_on(BrowsingMemory::load(store, super::SEGMENT_SIZE))
        .map_err(|err| err.to_string())?;
    let context = ImportContext {
        device,
        application: APPLICATION,
        handler: APPLICATION,
        privacy: PRIVACY,
    };
    for trace in memory.traces() {
        for record in imported_records(trace, &context, &address_container) {
            if stop_after.is_some_and(|limit| report.added >= limit) {
                return Ok(report);
            }
            if log.append(store, record).map_err(|err| err.to_string())? {
                report.added += 1;
            } else {
                report.present += 1;
            }
        }
    }
    pollster::block_on(store.put(IMPORT_MARKER, b"complete")).map_err(|err| err.to_string())?;
    report.complete = true;
    Ok(report)
}
