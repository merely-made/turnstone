// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

/// What the address pill says about a page's transport (synthesis D20).
/// Engines hand over no certificate facts, so the scheme alone decides and
/// `https` stays unmarked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrustMark {
    NotEncrypted,
    PinnedCertificate,
    Local,
}

/// The schemes each mark covers. A scheme in no row carries no mark.
const MARKS: &[(TrustMark, &[&str])] = &[
    (
        TrustMark::NotEncrypted,
        &["http", "ws", "ftp", "gopher", "finger", "spartan", "nex", "guppy"],
    ),
    (TrustMark::PinnedCertificate, &["gemini", "titan"]),
    (TrustMark::Local, &["mere", "file", "about", "data"]),
];

impl TrustMark {
    pub(crate) fn for_address(address: &str) -> Option<Self> {
        let scheme = address.split_once(':')?.0;
        MARKS
            .iter()
            .find(|(_, schemes)| schemes.iter().any(|known| scheme.eq_ignore_ascii_case(known)))
            .map(|(mark, _)| *mark)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::NotEncrypted => "Not encrypted",
            Self::PinnedCertificate => "Pinned certificate",
            Self::Local => "Local",
        }
    }

    /// Only an unencrypted address is a warning.
    pub(crate) fn warns(self) -> bool {
        self == Self::NotEncrypted
    }
}

#[cfg(test)]
mod tests {
    use super::TrustMark;

    #[test]
    fn the_scheme_decides_the_mark_and_https_carries_none() {
        for (address, mark) in [
            ("http://example.test/", Some(TrustMark::NotEncrypted)),
            ("HTTP://example.test/", Some(TrustMark::NotEncrypted)),
            ("gopher://example.test/1/", Some(TrustMark::NotEncrypted)),
            ("https://example.test/", None),
            ("gemini://capsule.test/", Some(TrustMark::PinnedCertificate)),
            ("mere://settings", Some(TrustMark::Local)),
            ("file:///c/notes.txt", Some(TrustMark::Local)),
            ("about:blank", Some(TrustMark::Local)),
            ("scroll://example.test/", None),
            ("localhost:8080", None),
            ("no scheme here", None),
        ] {
            assert_eq!(TrustMark::for_address(address), mark, "{address}");
        }
        assert!(TrustMark::NotEncrypted.warns());
        assert!(!TrustMark::Local.warns());
    }
}
