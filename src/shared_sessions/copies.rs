use kernel::graph::Graph;
use kernel::persistence::GraphSnapshot;
use pandect::{NodeFacetStore, SessionId};
use std::io;
use std::path::{Path, PathBuf};

use crate::session_graph_file::write_bytes_with_backup;

const DIRECTORY: &str = "shared-sessions";
const VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub(crate) struct SharedCopies(PathBuf);

#[derive(Default)]
pub(crate) struct SharedCopy {
    pub(crate) held: Option<(SessionId, Graph)>,
    pub(crate) trashed: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored<H> {
    version: u32,
    trashed: bool,
    held: Option<H>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Held {
    session: SessionId,
    graph: GraphSnapshot,
    facets: NodeFacetStore,
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl SharedCopies {
    pub(crate) fn under(data_root: &Path) -> Self {
        Self(data_root.join(DIRECTORY))
    }

    fn path(&self, local: SessionId) -> PathBuf {
        self.0.join(format!("{}.json", local.as_uuid()))
    }

    pub(crate) fn has(&self, local: SessionId) -> bool {
        self.path(local).is_file()
    }

    pub(crate) fn start(&self, local: SessionId) -> Result<(), String> {
        self.save(local, &SharedCopy::default())
    }

    pub(crate) fn load(&self, local: SessionId) -> Result<Option<SharedCopy>, String> {
        let bytes = match std::fs::read(self.path(local)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(err(error)),
        };
        let stored: Stored<Held> = serde_json::from_slice(&bytes).map_err(err)?;
        if stored.version != VERSION {
            return Err(format!("unknown shared session version {}", stored.version));
        }
        let held = match stored.held {
            Some(held) => {
                let mut graph = Graph::try_from_snapshot(&held.graph).map_err(err)?;
                graph.install_facets(held.facets).map_err(err)?;
                Some((held.session, graph))
            },
            None => None,
        };
        Ok(Some(SharedCopy {
            held,
            trashed: stored.trashed,
        }))
    }

    pub(crate) fn save(&self, local: SessionId, copy: &SharedCopy) -> Result<(), String> {
        let held = copy.held.as_ref().map(|(session, graph)| {
            serde_json::json!({
                "session": session,
                "graph": graph.to_snapshot(),
                "facets": graph.facets(),
            })
        });
        let stored = serde_json::json!({
            "version": VERSION,
            "trashed": copy.trashed,
            "held": held,
        });
        let bytes = serde_json::to_vec(&stored).map_err(err)?;
        write_bytes_with_backup(&self.path(local), &bytes).map_err(err)
    }

    pub(crate) fn all(&self) -> Result<Vec<SessionId>, String> {
        let entries = match std::fs::read_dir(&self.0) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(err(error)),
        };
        let mut found = Vec::new();
        for entry in entries {
            let path = entry.map_err(err)?.path();
            let id = path
                .file_stem()
                .and_then(|stem| stem.to_str()?.parse().ok());
            if path.extension().is_some_and(|kind| kind == "json")
                && let Some(id) = id
            {
                found.push(SessionId::from_uuid(id));
            }
        }
        Ok(found)
    }

    pub(super) fn adopt(&self, sessions: &Path, id: SessionId, graph: Graph) -> Result<(), String> {
        let directory = sessions.join(id.as_uuid().to_string());
        let lease =
            crate::session_persistence::SessionWriteLease::acquire(&directory).map_err(err)?;
        let writer = crate::session_persistence::SessionPersistence::writable_with_lease(
            directory.clone(),
            Some(pandect::graph_placement::PlacementProfile::RecordedStrataV1),
            lease,
        );
        let graph = browsing::beside::without_bin(&graph)?;
        writer.save_graph(&directory, &graph).map_err(err)?;
        let copy = SharedCopy {
            held: Some((id, graph)),
            trashed: false,
        };
        self.save(id, &copy)
    }
}
