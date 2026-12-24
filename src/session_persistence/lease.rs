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
        std::fs::create_dir_all(directory)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(directory.join(".turnstone-session-writer.lock"))?;
        file.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => io::Error::new(
                io::ErrorKind::WouldBlock,
                "another process owns this session writer",
            ),
            std::fs::TryLockError::Error(error) => error,
        })?;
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
