use domain_store::choices::{self, Location};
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
    // Device metadata, outside the synchronized graph. Once a shared copy
    // has a known owner, a missing or replaced pointer is not a migration.
    #[serde(default)]
    owner: Option<(uuid::Uuid, uuid::Uuid)>,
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

    // This device-only pointer must be readable before any door is opened.
    // It is not part of the shared graph, not even as a session facet.
    pub(crate) fn location(&self, local: SessionId) -> Result<Option<Location>, String> {
        choices::offline(&self.path(local).with_extension("mere"))
    }

    pub(crate) fn bind(&self, local: SessionId, here: Location) -> Result<(), String> {
        match self.location(local)? {
            Some(previous) if previous != here => {
                Err("This browsing session belongs to another persona or Mere".into())
            },
            Some(_) => Ok(()),
            None => choices::remember_offline(&self.path(local).with_extension("mere"), here),
        }
    }

    pub(crate) fn workspace(local: SessionId) -> String {
        format!("browsing/{}", local.as_uuid())
    }

    fn owner(&self, local: SessionId) -> Result<Option<(uuid::Uuid, uuid::Uuid)>, String> {
        Ok(self
            .location(local)?
            .map(|l| (*l.persona.as_uuid(), l.home.0)))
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
        if stored.owner.is_some() && stored.owner != self.owner(local)? {
            return Err("Restore this session's original persona and Mere address".into());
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
            "owner": self.owner(local)?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use domain_store::choices::{Book, Opening};
    use identity::PersonaId;

    #[test]
    fn restart_binds_the_session_not_the_new_default() {
        let root = tempfile::tempdir().unwrap();
        let persona = PersonaId::new();
        let personal = Location::personal(persona);
        let mut other = personal;
        other.home.0 = uuid::Uuid::new_v4();
        let first = SessionId::new();
        let second = SessionId::new();
        let copies = SharedCopies::under(root.path());
        let book = Book::new(root.path(), crate::identity::CUSTODY_APP, persona);
        copies.start(first).unwrap();
        copies.bind(first, other).unwrap();
        copies.start(second).unwrap();
        copies.bind(second, personal).unwrap();
        book.remember(Opening::New, personal).unwrap();
        drop(copies);

        let reopened = SharedCopies::under(root.path());
        assert_eq!(book.resolve(Opening::New, None).unwrap(), personal);
        assert_eq!(reopened.location(first).unwrap(), Some(other));
        assert_eq!(reopened.location(second).unwrap(), Some(personal));
        assert_eq!(reopened.all().unwrap().len(), 2);
        assert!(reopened.bind(first, personal).is_err());
        assert!(
            reopened
                .bind(first, Location::personal(PersonaId::new()))
                .is_err()
        );
        assert_eq!(reopened.location(first).unwrap(), Some(other));
        let graph = std::fs::read_to_string(reopened.path(first)).unwrap();
        assert!(!graph.contains(&other.home.0.to_string()));
        reopened.save(first, &SharedCopy::default()).unwrap();
        let file = reopened.path(first).with_extension("mere");
        std::fs::remove_file(&file).unwrap();
        assert!(reopened.load(first).is_err());
        choices::remember_offline(&file, personal).unwrap();
        assert!(reopened.load(first).is_err());
        choices::remember_offline(&file, other).unwrap();
        assert!(reopened.load(first).unwrap().is_some());
        std::fs::write(reopened.path(first).with_extension("mere"), b"bad").unwrap();
        assert!(reopened.location(first).is_err());
        assert!(reopened.bind(first, personal).is_err());
    }
}
