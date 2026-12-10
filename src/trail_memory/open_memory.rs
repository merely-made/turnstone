// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Open the store, seed the schema engram, import any stored browsing traces
/// into access history (once; see `access_import_run`), and load the access
/// history. An error disables capture until the next `Reopen` — a browser that
/// cannot remember must still browse.
pub(super) fn open_memory(
    dir: &Path,
    capture_library: &crate::place::captured_collection::LocalCaptureLibrary,
    limits: &crate::research_storage::StorageLimits,
) -> Result<(FjallStore, AccessLog), crate::research_storage::SourceReadError> {
    if let Err(err) = std::fs::create_dir_all(dir) {
        capture_library.unavailable(format!("create session capture directory: {err}"));
        tracing::warn!(%err, dir = %dir.display(), "trail memory: create dir failed; capture disabled until reopen");
        return Err(crate::research_storage::SourceReadError::open(
            "Session capture",
            muniment::StoreError::Backend(format!("create session capture directory: {err}")),
        ));
    }
    let mut store = match FjallStore::open_with_limits(dir, limits.owner()) {
        Ok(store) => store,
        Err(err) => {
            capture_library.unavailable(format!("open session capture store: {err}"));
            tracing::warn!(%err, dir = %dir.display(), "trail memory: open failed; capture disabled until reopen");
            return Err(crate::research_storage::SourceReadError::open(
                "Session capture",
                err,
            ));
        },
    };
    let mut bounded = crate::research_storage::BudgetStore {
        store: &store,
        budget: limits.budget(),
    };
    if let Err(err) = pollster::block_on(bootstrap_browsing_schema(&mut bounded)) {
        capture_library.unavailable(format!("bootstrap browsing schema: {err}"));
        tracing::warn!(%err, "trail memory: schema bootstrap failed; capture disabled until reopen");
        return Err(err.into());
    }
    let loaded = AccessLog::load(&mut store).map_err(|err| err.to_string());
    let mut log = match loaded {
        Ok(log) => log,
        Err(err) => {
            capture_library.unavailable(format!("load access history: {err}"));
            tracing::warn!(%err, "trail memory: access history load failed; capture disabled until reopen");
            return Err(crate::research_storage::SourceReadError::open(
                "Session capture",
                muniment::StoreError::Backend(err),
            ));
        },
    };
    // An import that cannot finish leaves the traces and the marker as they
    // were; the next open tries again, and browsing goes on.
    match access_import_run::run(&mut store, &mut log, &device_id::PLACEHOLDER.to_owned(), None) {
        Ok(report) if report.added > 0 => {
            tracing::info!(added = report.added, "trail memory: imported stored browsing traces");
        },
        Ok(_) => {},
        Err(err) => {
            tracing::warn!(%err, "trail memory: trace import unfinished; it resumes at next open");
        },
    }
    let mut bounded = crate::research_storage::BudgetStore {
        store: &store,
        budget: limits.budget(),
    };
    if let Err(error) = crate::place::captured_collection::refresh_local_capture_library(
        &mut bounded,
        dir,
        capture_library,
    ) {
        capture_library.unavailable(error);
    }
    drop(bounded);
    Ok((store, log))
}
