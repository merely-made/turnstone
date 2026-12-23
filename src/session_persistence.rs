use kernel::graph::Graph;
use std::io;
use std::path::{Path, PathBuf};

mod lease;
mod saving;

pub(crate) use lease::SessionWriteLease;

pub(crate) fn require_complete_file(path: &Path) -> io::Result<bool> {
    if path.try_exists()? {
        return Ok(true);
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    for suffix in ["previous", "tmp"] {
        let evidence = path.with_extension(format!("{extension}.{suffix}"));
        if evidence.try_exists()? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "incomplete replacement at {}; preserved {}",
                    path.display(),
                    evidence.display()
                ),
            ));
        }
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        let prefix = format!("{}.", name.to_string_lossy());
        match std::fs::read_dir(parent) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry?;
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if name.starts_with(&prefix) && name.ends_with(".tmp") {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!(
                                "incomplete replacement at {}; preserved {}",
                                path.display(),
                                entry.path().display()
                            ),
                        ));
                    }
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {},
            Err(error) => return Err(error),
        }
    }
    Ok(false)
}

#[derive(Clone, Debug)]
pub(crate) enum SessionPersistence<P> {
    Unbound,
    Writable {
        directory: PathBuf,
        placement: Option<P>,
        lease: SessionWriteLease,
    },
    Refused {
        directory: PathBuf,
        reason: String,
    },
}

impl<P: Copy> SessionPersistence<P> {
    pub(crate) fn writable(directory: PathBuf, placement: Option<P>) -> io::Result<Self> {
        let lease = SessionWriteLease::acquire(&directory)?;
        Ok(Self::writable_with_lease(directory, placement, lease))
    }

    pub(crate) fn writable_with_lease(
        directory: PathBuf,
        placement: Option<P>,
        lease: SessionWriteLease,
    ) -> Self {
        Self::Writable {
            directory,
            placement,
            lease,
        }
    }

    pub(crate) fn refused(directory: PathBuf, reason: String) -> Self {
        Self::Refused { directory, reason }
    }

    pub(crate) fn owns_directory(&self, directory: &Path) -> bool {
        matches!(self, Self::Writable { directory: owner, .. } if owner == directory)
    }

    pub(crate) fn placement_for(&self, directory: &Path) -> io::Result<Option<P>> {
        self.authority(directory).map(|(placement, _)| placement)
    }

    fn authority(&self, directory: &Path) -> io::Result<(Option<P>, &SessionWriteLease)> {
        match self {
            Self::Writable {
                directory: owner,
                placement,
                lease,
            } if owner == directory => Ok((*placement, lease)),
            Self::Writable { .. } => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "graph runtime belongs to a different session directory",
            )),
            Self::Unbound => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "graph runtime has no session persistence authority",
            )),
            Self::Refused { directory, reason } => Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "session persistence refused at {}: {reason}",
                    directory.display()
                ),
            )),
        }
    }

    pub(crate) fn clear_placement(&mut self) {
        if let Self::Writable { placement, .. } = self {
            *placement = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_writer_lease_is_exclusive_and_clone_scoped() {
        let root = tempfile::tempdir().unwrap();
        let lease = SessionWriteLease::acquire(root.path()).unwrap();
        assert!(SessionWriteLease::acquire(root.path()).is_err());
        let shared = lease.clone();
        drop(lease);
        assert!(SessionWriteLease::acquire(root.path()).is_err());
        drop(shared);
        assert!(SessionWriteLease::acquire(root.path()).is_ok());
    }

    #[test]
    fn replacement_fault_preserves_existing_target_and_backup_on_restore_and_drop() {
        for explicit_restore in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let target = root.path().join("graph.json");
            let backup = root.path().join("graph.json.previous");
            std::fs::write(&target, b"current committed graph").unwrap();
            std::fs::write(&backup, b"earlier committed graph").unwrap();
            let fault = BlockedReplacement::new(&target);
            assert!(target.is_dir());
            assert!(backup.is_dir());
            assert_eq!(
                fault.read_preserved(&target).unwrap(),
                b"current committed graph"
            );
            if explicit_restore {
                fault.restore();
            } else {
                drop(fault);
            }
            assert_eq!(std::fs::read(&target).unwrap(), b"current committed graph");
            assert_eq!(std::fs::read(&backup).unwrap(), b"earlier committed graph");
        }
    }

    #[test]
    fn interrupted_replacement_is_not_a_fresh_writable_session() {
        let root = std::env::temp_dir().join(format!(
            "turnstone-replacement-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let target = root.join("graph.json");
        assert!(!require_complete_file(&target).unwrap());
        for suffix in ["previous", "tmp"] {
            let evidence = target.with_extension(format!("json.{suffix}"));
            std::fs::write(&evidence, b"retained graph").unwrap();
            assert!(require_complete_file(&target).is_err());
            assert_eq!(std::fs::read(&evidence).unwrap(), b"retained graph");
            std::fs::remove_file(evidence).unwrap();
        }
        std::fs::write(&target, b"successfully installed graph").unwrap();
        assert!(require_complete_file(&target).unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
pub(crate) struct BlockedReplacement {
    target: PathBuf,
    held: PathBuf,
    backup: PathBuf,
    held_backup: PathBuf,
    had_backup: bool,
    had_original: bool,
    active: bool,
}

#[cfg(test)]
impl BlockedReplacement {
    pub(crate) fn new(target: &Path) -> Self {
        let held = target.with_extension("fixture-held");
        let backup = target.with_extension(format!(
            "{}.previous",
            target.extension().unwrap().to_string_lossy()
        ));
        let held_backup = target.with_extension("fixture-held-backup");
        assert!(
            !held.exists() && !held_backup.exists(),
            "fault fixture must own fresh paths"
        );
        let had_backup = backup.exists();
        if had_backup {
            assert!(
                backup.is_file(),
                "existing backup must be a regular test file"
            );
            std::fs::rename(&backup, &held_backup).unwrap();
        }
        let had_original = target.exists();
        if had_original {
            std::fs::rename(target, &held).unwrap();
        }
        std::fs::create_dir(target).unwrap();
        std::fs::create_dir(&backup).unwrap();
        Self {
            target: target.into(),
            held,
            backup,
            held_backup,
            had_backup,
            had_original,
            active: true,
        }
    }
    pub(crate) fn read_preserved(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(if path == self.target && self.had_original {
            &self.held
        } else {
            path
        })
    }
    pub(crate) fn restore(mut self) {
        self.reset().unwrap();
    }
    fn reset(&mut self) -> io::Result<()> {
        if !self.active {
            return Ok(());
        }
        if self.target.is_dir() {
            std::fs::remove_dir(&self.target)?;
        } else if self.target.exists() {
            std::fs::remove_file(&self.target)?;
        }
        std::fs::remove_dir(&self.backup)?;
        if self.had_backup {
            std::fs::rename(&self.held_backup, &self.backup)?;
        }
        if self.had_original {
            std::fs::rename(&self.held, &self.target)?;
        }
        self.active = false;
        Ok(())
    }
}
#[cfg(test)]
impl Drop for BlockedReplacement {
    fn drop(&mut self) {
        let _ = self.reset();
    }
}
