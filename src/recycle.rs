use std::path::{Path, PathBuf};

use std::sync::mpsc::Receiver;
use std::time::{SystemTime, UNIX_EPOCH};

use armillary::{ActorHandle, Emitter, Wake, spawn_named};
use eidetic::{
    DeletedNode, Store, clear_deleted, list_deleted, purge_deleted, record_deleted,
};
use muniment::FjallStore;

use crate::action::{RemovedRecord, Update};
use crate::shared_sessions::BinChange;

const RETENTION_DAYS: u64 = 30;
const DAY_MS: u64 = 86_400_000;

pub enum BinCommand {
    Record(RemovedRecord),
    Reopen(PathBuf),
    TakeIn(PathBuf, BinChange),
    Empty,
    Release(std::sync::mpsc::SyncSender<()>),
}

pub fn bin_dir(session_dir: &Path) -> PathBuf {
    session_dir.join("bin")
}

fn to_record(d: DeletedNode) -> Option<RemovedRecord> {
    let Ok(node_id) = d.node_id.parse::<uuid::Uuid>() else {
        tracing::warn!(node_id = %d.node_id, "recycle bin: unparseable node id; record skipped");
        return None;
    };
    Some(RemovedRecord {
        node_id,
        url: d.url,
        title: d.title,
        tags: d.tags,
        deleted_at_ms: d.deleted_at_ms,
        nested: d.nested,
        facets: d.facets,
    })
}

fn to_deleted(r: &RemovedRecord, graph_id: Option<String>) -> DeletedNode {
    DeletedNode {
        node_id: r.node_id.to_string(),
        url: r.url.clone(),
        title: r.title.clone(),
        tags: r.tags.clone(),
        graph_id,
        deleted_at_ms: r.deleted_at_ms,
        nested: r.nested.clone(),
        facets: r.facets.clone(),
    }
}

fn open(dir: &Path) -> Result<FjallStore, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    FjallStore::open(dir).map_err(|e| e.to_string())
}

fn retire_then_list(store: &mut dyn Store, bin_dir: &Path, out: &Emitter<Update>) {
    if let Ok(deleted) = pollster::block_on(list_deleted(store)) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let proposal = incipit_session::furnace::propose_retirement(&deleted, RETENTION_DAYS * DAY_MS, now_ms);
        if !proposal.is_empty() {
            if let Some(session_dir) = bin_dir.parent() {
                for d in &deleted {
                    if proposal.node_ids.contains(&d.node_id)
                        && let Some(log_id) = &d.nested
                    {
                        crate::denizen::purge_archived_world(session_dir, log_id);
                    }
                }
            }
            match pollster::block_on(incipit_session::furnace::apply_retirement(store, &proposal)) {
                Ok(n) => tracing::info!(retired = n, "recycle bin: retired aged-out tombstones"),
                Err(err) => tracing::warn!(%err, "recycle bin: retirement pass failed"),
            }
        }
    }
    emit_list(store, bin_dir, out);
}

fn take_in(store: &mut dyn Store, bin_dir: &Path, change: BinChange) -> Result<(), String> {
    let held = pollster::block_on(list_deleted(store)).map_err(|error| error.to_string())?;
    for page in change.gone {
        let page = page.to_string();
        let replaced = change.added.iter().any(|added| added.node_id.to_string() == page);
        let worlds = held.iter().filter(|held| held.node_id == page && !replaced);
        for world in worlds.filter_map(|held| held.nested.as_ref()) {
            if let Some(session_dir) = bin_dir.parent() {
                crate::denizen::purge_archived_world(session_dir, world);
            }
        }
        pollster::block_on(purge_deleted(store, &page)).map_err(|error| error.to_string())?;
    }
    for record in change.added {
        let record = to_deleted(&record, None);
        if !held.contains(&record) {
            pollster::block_on(record_deleted(store, &record)).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn emit_list(store: &mut dyn Store, bin_dir: &Path, out: &Emitter<Update>) {
    match pollster::block_on(list_deleted(store)) {
        Ok(deleted) => {
            let mut records: Vec<RemovedRecord> =
                deleted.into_iter().filter_map(to_record).collect();
            records.sort_by_key(|r| std::cmp::Reverse(r.deleted_at_ms));
            out.emit(Update::BinListed { records });
            out.emit(Update::BinReady {
                directory: bin_dir.to_path_buf(),
            });
        },
        Err(err) => out.emit(Update::BinFailed {
            error: format!("list: {err}"),
        }),
    }
}

pub(crate) fn spawn_bin_for_session(
    wake: Wake,
    dir: Option<PathBuf>,
) -> (ActorHandle<BinCommand>, Receiver<Update>) {
    spawn_named(
        "recycle-bin",
        wake,
        move |commands, out: Emitter<Update>| {
            let mut current_dir = dir.clone().unwrap_or_default();
            let mut store = match dir.as_ref().map(|dir| open(dir)).transpose() {
                Ok(Some(mut store)) => {
                    retire_then_list(&mut store, &current_dir, &out);
                    Some(store)
                },
                Ok(None) => None,
                Err(err) => {
                    out.emit(Update::BinFailed {
                        error: format!("open {}: {err}", current_dir.display()),
                    });
                    None
                },
            };
            while let Ok(command) = commands.recv() {
                match command {
                    BinCommand::Record(record) => {
                        let Some(store) = store.as_mut() else {
                            out.emit(Update::BinFailed {
                                error: "record: the bin store is not open".to_string(),
                            });
                            continue;
                        };
                        let deleted = to_deleted(&record, None);
                        if let Err(err) = pollster::block_on(record_deleted(store, &deleted)) {
                            out.emit(Update::BinFailed {
                                error: format!("record: {err}"),
                            });
                            continue;
                        }
                        emit_list(store, &current_dir, &out);
                    },
                    BinCommand::Empty => {
                        let Some(store) = store.as_mut() else {
                            out.emit(Update::BinFailed {
                                error: "empty: the bin store is not open".to_string(),
                            });
                            continue;
                        };
                        if let (Ok(deleted), Some(session_dir)) = (
                            pollster::block_on(list_deleted(store)),
                            current_dir.parent().map(std::path::Path::to_path_buf),
                        ) {
                            for d in &deleted {
                                if let Some(log_id) = &d.nested {
                                    crate::denizen::purge_archived_world(&session_dir, log_id);
                                }
                            }
                        }
                        if let Err(err) = pollster::block_on(clear_deleted(store)) {
                            out.emit(Update::BinFailed {
                                error: format!("empty: {err}"),
                            });
                            continue;
                        }
                        emit_list(store, &current_dir, &out);
                    },
                    BinCommand::TakeIn(dir, change) => {
                        let Some(store) = store.as_mut().filter(|_| dir == current_dir) else {
                            continue;
                        };
                        if let Err(error) = take_in(store, &current_dir, change) {
                            out.emit(Update::BinFailed {
                                error: format!("take in: {error}"),
                            });
                        }
                        emit_list(store, &current_dir, &out);
                    },
                    BinCommand::Release(ack) => {
                        store = None;
                        let _ = ack.send(());
                    },
                    BinCommand::Reopen(dir) => match open(&dir) {
                        Ok(mut fresh) => {
                            retire_then_list(&mut fresh, &dir, &out);
                            store = Some(fresh);
                            current_dir = dir;
                        },
                        Err(err) => {
                            store = None;
                            out.emit(Update::BinFailed {
                                error: format!("reopen {}: {err}", dir.display()),
                            });
                        },
                    },
                }
            }
        },
    )
}
