// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Visits held while custody is locked are filed where they happened (synthesis
//! D51): each remembers its session, and on unlock a visit of another session
//! is written to that session's history store without touching the open one.

use std::path::{Path, PathBuf};

use muniment::FjallStore;
use pandect::access::AccessRecord;

use super::{AccessLog, memory_dir};

/// Where a session's memory store is: the live session directory's, else the
/// newest trashed copy's (a trashed session can be recovered, so it still
/// exists). None once the session is gone (purged).
pub(crate) fn session_memory_dir(
    data_root: &Path,
    session: crate::panes::SessionId,
) -> Option<PathBuf> {
    let live = crate::session::session_dir(data_root, session);
    if live.is_dir() {
        return Some(memory_dir(&live));
    }
    let trash = crate::session::sessions_root(data_root)
        .join(crate::session::manifest_store::TRASH_DIR);
    let name = session.as_uuid().to_string();
    let stamped = format!("{name}-");
    std::fs::read_dir(trash)
        .ok()?
        .flatten()
        .filter(|entry| {
            let file = entry.file_name();
            let file = file.to_string_lossy();
            (file == name || file.starts_with(&stamped)) && entry.path().is_dir()
        })
        .max_by_key(|entry| {
            entry
                .metadata()
                .and_then(|meta| meta.modified())
                .unwrap_or(std::time::SystemTime::UNIX_EPOCH)
        })
        .map(|entry| memory_dir(&entry.path()))
}

/// Save finished records, by id, to the history store at `directory`. When
/// that is the open session's store (`open`), the actor's own handle takes
/// them. Otherwise the store is opened, appended to and closed here; it is
/// another directory, so it holds its own lock and the open store is not
/// disturbed. True when the open store gained records.
pub(super) fn file(
    directory: &Path,
    records: Vec<AccessRecord>,
    limits: &Result<crate::research_storage::StorageLimits, String>,
    open: Option<&mut (FjallStore, AccessLog)>,
) -> bool {
    if let Some((store, log)) = open {
        return match log.adopt(store, records) {
            Ok(added) => added > 0,
            Err(err) => {
                tracing::warn!(%err, "trail memory: held visits not saved");
                false
            },
        };
    }
    let limits = match limits {
        Ok(limits) => limits,
        Err(err) => {
            tracing::warn!(%err, "trail memory: held visits not saved; storage limits unreadable");
            return false;
        },
    };
    let filed = std::fs::create_dir_all(directory)
        .map_err(|err| err.to_string())
        .and_then(|()| {
            FjallStore::open_with_limits(directory, limits.owner()).map_err(|err| err.to_string())
        })
        .and_then(|mut store| {
            let mut log = AccessLog::load(&mut store).map_err(|err| err.to_string())?;
            log.adopt(&mut store, records).map_err(|err| err.to_string())
        });
    if let Err(err) = filed {
        tracing::warn!(%err, dir = %directory.display(), "trail memory: held visits not saved to their session");
    }
    false
}
