use kernel::graph::Graph;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

#[derive(Clone)]
pub(crate) struct SessionWriteLease(Arc<Lease>);

struct Lease {
    _file: File,
    orders: AtomicU64,
    written: Mutex<Written>,
}

impl std::fmt::Debug for SessionWriteLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionWriteLease")
    }
}

impl SessionWriteLease {
    pub(crate) fn acquire(directory: &Path) -> io::Result<Self> {
        // Windows cannot rename a session into trash with its lock open inside it.
        // Keep the lease held through the move; legacy data roots still lock in place.
        let lock = match (directory.ancestors().nth(2), directory.file_name().and_then(|id| id.to_str())) {
            (Some(root), Some(id))
                if directory.parent() == Some(crate::session::sessions_root(root).as_path())
                    && uuid::Uuid::parse_str(id).is_ok() =>
            {
                root.join(".session-writers").join(format!("{id}.lock"))
            },
            _ => directory.join(".turnstone-session-writer.lock"),
        };
        if let Some(parent) = lock.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock)?;
        file.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => io::Error::new(
                io::ErrorKind::WouldBlock,
                "another process owns this session writer",
            ),
            std::fs::TryLockError::Error(error) => error,
        })?;
        std::fs::create_dir_all(directory)?;
        Ok(Self(Arc::new(Lease {
            _file: file,
            orders: AtomicU64::new(0),
            written: Mutex::default(),
        })))
    }

    pub(super) fn next_order(&self) -> u64 {
        self.0.orders.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(super) fn written(&self) -> MutexGuard<'_, Written> {
        self.0
            .written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
pub(super) struct Written {
    pub(super) graph: u64,
    pub(super) facets: u64,
    kept: Option<Kept>,
}

struct Kept {
    graph: Arc<Graph>,
    files: Files,
}

type Files = [(u64, SystemTime); 2];

impl Written {
    pub(super) fn keep(&mut self, directory: &Path, graph: Arc<Graph>) {
        self.kept = files(directory).map(|files| Kept { graph, files });
    }

    pub(super) fn take_kept(&mut self, directory: &Path) -> Option<Arc<Graph>> {
        let kept = self.kept.take()?;
        (files(directory) == Some(kept.files)).then_some(kept.graph)
    }
}

fn files(directory: &Path) -> Option<Files> {
    let seen = |name: &str| {
        let file = std::fs::metadata(directory.join(name)).ok()?;
        Some((file.len(), file.modified().ok()?))
    };
    Some([
        seen(pandect::session_graph_store::GRAPH_FILE)?,
        seen(pandect::NODE_FACETS_FILE)?,
    ])
}
