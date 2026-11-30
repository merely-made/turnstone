// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Whether a presentation the endpoint disclosed answers the requested
/// address.
///
/// A place-held address is the one case where the two strings differ on
/// purpose: the holder discloses its own local address, which a visitor has
/// no way to know and no business knowing. The path inside the vault is the
/// part both ends agree on, so that is what is compared. Which hub the
/// request reached has already decided whose vault this is.
pub(super) fn address_matches(requested: &str, disclosed: &str) -> bool {
    if requested == disclosed {
        return true;
    }
    let Some((_, path)) = parse_place_held_address(requested) else {
        return false;
    };
    let tail = format!("/{path}");
    disclosed.len() > tail.len() && disclosed.ends_with(&tail)
}

/// The pinned Knot directory projection discloses absolute file paths without
/// URI escaping. Translate only a canonical, local file URI at the hosted
/// directory boundary. Other endpoint address contracts stay exact.
pub(super) fn directory_file_disclosure(address: &str) -> Option<String> {
    if !address.starts_with("file:///") {
        return None;
    }
    let url = url::Url::parse(address).ok()?;
    let path = url.to_file_path().ok()?;
    if url::Url::from_file_path(&path).ok()?.as_str() != address {
        return None;
    }
    let path = path.to_str()?;
    #[cfg(windows)]
    return Some(format!("file:///{}", path.replace('\\', "/")));
    #[cfg(not(windows))]
    Some(format!("file://{path}"))
}

impl KnotDocumentSession {
    pub(crate) fn matches_local_note_address(&self, requested: &str) -> bool {
        if self.visiting || self.hub.directory.is_none() {
            return false;
        }
        directory_file_disclosure(requested).is_some_and(|address| address == self.address())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_uri_disclosure_keeps_spaces_and_escaped_literals_distinct() {
        let root = tempfile::tempdir().unwrap();
        let spaced = root.path().join("Café notes #1.djot");
        let literal = root.path().join("Café%20notes #1.djot");
        let spaced = url::Url::from_file_path(spaced).unwrap();
        let literal = url::Url::from_file_path(literal).unwrap();
        let disclosed = directory_file_disclosure(spaced.as_str()).unwrap();
        assert!(disclosed.ends_with("/Café notes #1.djot"));
        assert!(
            directory_file_disclosure(literal.as_str())
                .unwrap()
                .ends_with("/Café%20notes #1.djot")
        );
        assert!(directory_file_disclosure(&format!("{spaced}?view=other")).is_none());
        assert!(directory_file_disclosure("file://another-host/notes.djot").is_none());
        assert!(directory_file_disclosure("knot://vault/one").is_none());
    }

    #[test]
    fn hosted_knot_opens_canonical_uris_with_spaces_and_percent_literals() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let (hub, _) = KnotHub::host(
            HostedKnot::Directory { root: root.clone() },
            None,
            None,
            65536,
            Arc::new(|| {}),
        )
        .unwrap();
        let documents = [
            ("Café notes.djot", "# Spaced\n"),
            ("Café%20notes.djot", "# Literal\n"),
        ];
        for (name, source) in documents {
            std::fs::write(root.join(name), source).unwrap();
        }
        for (name, source) in documents {
            let request = url::Url::from_file_path(root.join(name))
                .unwrap()
                .to_string();
            let opened = hub
                .open(&request)
                .expect("the hosted directory admits the note");
            assert_eq!(opened.binding.editable.source, source);
            let note =
                KnotDocumentSession::new(hub.clone(), opened, (800, 600), false, false, false);
            assert!(note.matches_local_note_address(&request));
        }
    }
}
