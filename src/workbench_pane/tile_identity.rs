// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! What a tile says about the page mounted in it (synthesis D9, D10): a mark,
//! the page's title and its host, shown in the tile's reading header.

use crate::browse::TrustMark;

/// The identity of the page at `address` titled `title`. The mark is the
/// address's scheme, a warning where the pill would warn (D20). A page without
/// a title is named by its address, which already carries the host.
pub(super) fn tile_identity(title: &str, address: &str) -> cambium::ReadIdentity {
    if let Ok(Some(kept)) = crate::kept_copies::parse_address(address) {
        return kept_identity(title, &kept.address);
    }
    let emblem = address
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase())
        .filter(|scheme| {
            !scheme.is_empty()
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        });
    let warns = TrustMark::for_address(address).is_some_and(TrustMark::warns);
    let title = title.trim();
    if title.is_empty() {
        return cambium::ReadIdentity {
            emblem,
            warns,
            title: address.to_owned(),
            host: None,
        };
    }
    cambium::ReadIdentity {
        emblem,
        warns,
        title: title.to_owned(),
        host: url::Url::parse(address)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_owned)),
    }
}

/// A kept copy says so, and describes none of the live page's transport: no
/// warning, and the host is where the page was kept from.
fn kept_identity(title: &str, original: &str) -> cambium::ReadIdentity {
    let title = title.trim();
    cambium::ReadIdentity {
        emblem: Some(crate::kept_copies::EMBLEM.into()),
        warns: false,
        title: if title.is_empty() { original } else { title }.to_owned(),
        host: url::Url::parse(original)
            .ok()
            .and_then(|parsed| parsed.host_str().map(str::to_owned)),
    }
}

#[cfg(test)]
mod tests {
    use super::tile_identity;

    #[test]
    fn a_titled_page_shows_its_scheme_title_and_host() {
        let identity = tile_identity("  Field Notes ", "https://example.org/notes?x=1");
        assert_eq!(identity.emblem.as_deref(), Some("https"));
        assert!(!identity.warns);
        assert_eq!(identity.line(), "Field Notes · example.org");
    }

    #[test]
    fn an_unencrypted_page_warns_and_a_local_one_does_not() {
        assert!(tile_identity("Old site", "HTTP://example.test/").warns);
        let local = tile_identity("Settings", "mere://settings");
        assert_eq!(local.emblem.as_deref(), Some("mere"));
        assert!(!local.warns);
    }

    #[test]
    fn a_kept_copy_says_so_and_never_warns_of_the_live_pages_transport() {
        let address = crate::kept_copies::address("http://old.example/notes", "ab12", "notes").unwrap();
        let identity = tile_identity(" Old notes ", &address);
        assert_eq!(identity.emblem.as_deref(), Some("kept copy"));
        assert!(!identity.warns);
        assert_eq!(identity.line(), "Old notes · old.example");
        let untitled = tile_identity("", &address);
        assert_eq!(untitled.title, "http://old.example/notes");
    }

    #[test]
    fn an_untitled_page_is_named_by_its_address_alone() {
        let identity = tile_identity("", "gemini://capsule.test/log");
        assert_eq!(identity.line(), "gemini://capsule.test/log");
        assert_eq!(identity.host, None);
    }

    #[test]
    fn a_page_without_a_host_shows_its_title_alone() {
        let identity = tile_identity("Notes", "file:///c/notes.txt");
        assert_eq!(identity.emblem.as_deref(), Some("file"));
        assert_eq!(identity.line(), "Notes");
        assert_eq!(tile_identity("Loose", "no scheme here").emblem, None);
    }
}
