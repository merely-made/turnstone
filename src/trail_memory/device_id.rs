// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The device id a visit carries (synthesis D43): the roster's, saved after
//! the first unlock. Turnstone reads the roster's id once custody can give it
//! and keeps the plain id in a small local file under the profile root, so
//! later visits carry it while custody is locked. Visits written before a
//! device is enrolled carry [`PLACEHOLDER`] and are not rewritten.
//!
//! The id is not a secret (peers see it in the roster), so the file is plain
//! text. It lives beside `current-session` in the profile root, not in a
//! session's graph, and nothing syncs it.

use std::path::{Path, PathBuf};

/// What a visit carries before any device identity is known.
pub(crate) const PLACEHOLDER: &str = "turnstone-device-unassigned";

/// The saved plain id, under the profile root.
pub(crate) const FILE_NAME: &str = "device-id";

/// Where the roster's device id for this machine comes from. An
/// implementation must never prompt, unlock or create a device identity: it
/// answers `None` while custody is locked, when no device is enrolled, or on
/// any failure.
pub(crate) trait RosterDevice {
    fn roster_device_id(&self) -> Option<String>;
}

fn path(root: &Path) -> PathBuf {
    root.join(FILE_NAME)
}

/// The id saved in the profile, if it holds one.
pub(crate) fn saved(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path(root)).ok()?;
    let id = text.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

fn save(root: &Path, id: &str) {
    let target = path(root);
    let staged = target.with_extension("tmp");
    let written = std::fs::write(&staged, id).and_then(|()| std::fs::rename(&staged, &target));
    if let Err(error) = written {
        tracing::warn!(%error, "device id: could not save the roster's id to the profile");
    }
}

/// The id to stamp on visits now. The roster's id wins when custody gives it
/// (and replaces a different saved one, as after a re-enrolment); otherwise
/// the saved id; otherwise the placeholder, which is never saved.
pub(crate) fn resolve(root: &Path, source: &dyn RosterDevice) -> String {
    let saved = saved(root);
    match source.roster_device_id() {
        Some(id) if saved.as_deref() == Some(id.as_str()) => id,
        Some(id) => {
            save(root, &id);
            id
        },
        None => saved.unwrap_or_else(|| PLACEHOLDER.to_owned()),
    }
}

/// The id with custody left out: the saved one, or the placeholder.
pub(crate) fn saved_or_placeholder(root: &Path) -> String {
    saved(root).unwrap_or_else(|| PLACEHOLDER.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Roster(Option<&'static str>);

    impl RosterDevice for Roster {
        fn roster_device_id(&self) -> Option<String> {
            self.0.map(str::to_owned)
        }
    }

    #[test]
    fn nothing_saved_and_custody_locked_is_the_placeholder() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(resolve(root.path(), &Roster(None)), PLACEHOLDER);
        assert_eq!(saved(root.path()), None);
    }

    #[test]
    fn unlocked_gives_the_roster_id_and_saves_it() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(resolve(root.path(), &Roster(Some("dev-1"))), "dev-1");
        assert_eq!(saved(root.path()).as_deref(), Some("dev-1"));
    }

    #[test]
    fn locked_again_gives_the_saved_id() {
        let root = tempfile::tempdir().unwrap();
        resolve(root.path(), &Roster(Some("dev-1")));
        assert_eq!(resolve(root.path(), &Roster(None)), "dev-1");
        assert_eq!(saved_or_placeholder(root.path()), "dev-1");
    }

    #[test]
    fn a_differing_roster_id_replaces_the_saved_one() {
        let root = tempfile::tempdir().unwrap();
        resolve(root.path(), &Roster(Some("dev-1")));
        assert_eq!(resolve(root.path(), &Roster(Some("dev-2"))), "dev-2");
        assert_eq!(saved(root.path()).as_deref(), Some("dev-2"));
        assert_eq!(resolve(root.path(), &Roster(None)), "dev-2");
    }

    #[test]
    fn no_enrolled_device_is_the_placeholder_and_saves_nothing() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(saved_or_placeholder(root.path()), PLACEHOLDER);
        assert_eq!(resolve(root.path(), &Roster(None)), PLACEHOLDER);
        assert!(!root.path().join(FILE_NAME).exists());
    }

    #[test]
    fn a_blank_saved_file_counts_as_nothing_saved() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join(FILE_NAME), "  \n").unwrap();
        assert_eq!(resolve(root.path(), &Roster(None)), PLACEHOLDER);
    }
}